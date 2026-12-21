use crate::files;
use prowiggly_engine::Document;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};

const MAX_PENDING: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Save,
    Png {
        sample: prowiggly_engine::FrameSample,
    },
    Sequence {
        wiggle: bool,
    },
}

#[derive(Debug)]
pub struct Completion {
    pub id: u64,
    pub action: Action,
    pub elapsed: Duration,
    pub result: Result<String, String>,
}

struct Job {
    reel: Option<crate::timelapse::Checkpoint>,
    sheet: Option<crate::annotations::Sheet>,
    id: u64,
    action: Action,
    snapshot: Document,
    path: PathBuf,
    cancelled: Arc<AtomicBool>,
}

pub struct Background {
    jobs: SyncSender<Job>,
    results: Receiver<Completion>,
    pending: Vec<(u64, Arc<AtomicBool>)>,
    next_id: u64,
}

impl Default for Background {
    fn default() -> Self {
        Self::new()
    }
}

impl Background {
    pub fn new() -> Self {
        let (jobs, incoming) = mpsc::sync_channel::<Job>(MAX_PENDING);
        let (outgoing, results) = mpsc::channel();
        // A spawn failure closes the channels and the next submit reports it.
        let _ = std::thread::Builder::new()
            .name("prowiggly-save-export".into())
            .spawn(move || {
                for job in incoming {
                    let started = Instant::now();
                    let result = job.run();
                    if outgoing
                        .send(Completion {
                            id: job.id,
                            action: job.action,
                            elapsed: started.elapsed(),
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            });
        Self {
            jobs,
            results,
            pending: Vec::with_capacity(MAX_PENDING),
            next_id: 1,
        }
    }

    #[cfg(test)]
    pub fn submit(
        &mut self,
        action: Action,
        document: &Document,
        path: &Path,
    ) -> Result<u64, String> {
        self.submit_sheet(
            action,
            document,
            path,
            &crate::annotations::Sheet::default(),
        )
    }
    #[cfg(test)]
    pub fn submit_sheet(
        &mut self,
        action: Action,
        document: &Document,
        path: &Path,
        sheet: &crate::annotations::Sheet,
    ) -> Result<u64, String> {
        self.submit_recorded(action, document, path, sheet, None)
    }
    pub fn submit_recorded(
        &mut self,
        action: Action,
        document: &Document,
        path: &Path,
        sheet: &crate::annotations::Sheet,
        reel: Option<crate::timelapse::Checkpoint>,
    ) -> Result<u64, String> {
        if !path
            .extension()
            .is_some_and(|part| part.eq_ignore_ascii_case("pwg"))
        {
            return Err("Choose a .pwg checkpoint path".into());
        }
        if self.pending.len() >= MAX_PENDING {
            return Err("Background queue is full".into());
        }
        let id = self.next_id;
        let following = id
            .checked_add(1)
            .ok_or("Background job counter exhausted")?;
        let cancelled = Arc::new(AtomicBool::new(false));
        let job = Job {
            reel,
            sheet: matches!(action, Action::Save).then(|| sheet.clone()),
            id,
            action,
            snapshot: document.snapshot(),
            path: path.to_path_buf(),
            cancelled: Arc::clone(&cancelled),
        };
        self.jobs
            .try_send(job)
            .map_err(|error| format!("Could not start background job: {error}"))?;
        self.next_id = following;
        self.pending.push((id, cancelled));
        Ok(id)
    }

    pub fn poll(&mut self) -> Vec<Completion> {
        let mut completed = Vec::new();
        loop {
            match self.results.try_recv() {
                Ok(event) => {
                    self.pending.retain(|(id, _)| *id != event.id);
                    completed.push(event);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    // A worker failure still releases the capture budget.
                    for (id, _) in self.pending.drain(..) {
                        completed.push(Completion {
                            id,
                            action: Action::Save,
                            elapsed: Duration::ZERO,
                            result: Err("File worker disconnected".into()),
                        });
                    }
                    break;
                }
            }
        }
        completed
    }

    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    pub fn cancel_all(&mut self) {
        for (_, flag) in &self.pending {
            flag.store(true, Ordering::Release);
        }
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        self.cancel_all();
    }
}

impl Job {
    fn run(&self) -> Result<String, String> {
        let check = || {
            if self.cancelled.load(Ordering::Acquire) {
                Err("Cancelled".into())
            } else {
                Ok(())
            }
        };
        check()?;
        match self.action {
            Action::Save => files::save_recorded(
                &self.path,
                &self.snapshot,
                self.sheet.as_ref().ok_or("Missing workspace snapshot")?,
                0,
                check,
                self.reel.clone(),
            ),
            Action::Png { sample } => {
                let output = self.path.with_extension("png");
                files::publish_png(&output, &self.snapshot, sample, check)?;
                Ok("PNG exported".into())
            }
            Action::Sequence { wiggle } => {
                let output =
                    self.path
                        .with_extension(if wiggle { "frames" } else { "no-wiggle.frames" });
                let frames = files::publish_sequence(&output, &self.snapshot, wiggle, check)?;
                Ok(format!("Exported {frames} samples"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prowiggly_engine::{Brush, Sample};
    use std::{fs, path::PathBuf, time::Instant};

    fn folder(test: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("prowiggly-io-{test}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        path
    }

    fn mark(doc: &mut Document, x: f32) {
        doc.paint(
            1,
            vec![Sample {
                x,
                y: 20.,
                pressure: 1.,
                time: 0,
            }],
            Brush::default(),
            7,
            0.,
            false,
        )
        .unwrap();
    }

    fn wait(worker: &mut Background, count: usize) -> Vec<Completion> {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut results = Vec::new();
        while results.len() < count && Instant::now() < deadline {
            results.extend(worker.poll());
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(results.len(), count);
        results
    }

    #[test]
    fn fifo_saves_publish_captured_revisions_while_editing_continues() {
        let path = folder("fifo").join("study.pwg");
        let mut worker = Background::new();
        let mut doc = Document::new(128, 64);
        mark(&mut doc, 20.);
        let first = doc.render(0, false);
        let first_id = worker.submit(Action::Save, &doc, &path).unwrap();
        mark(&mut doc, 60.);
        let second = doc.render(0, false);
        let second_id = worker.submit(Action::Save, &doc, &path).unwrap();
        mark(&mut doc, 100.);
        assert!(worker.submit(Action::Save, &doc, &path).is_err());
        let results = wait(&mut worker, 2);
        assert_eq!(
            results.iter().map(|r| r.id).collect::<Vec<_>>(),
            [first_id, second_id]
        );
        assert!(results.iter().all(|r| r.result.is_ok()), "{results:?}");
        assert_eq!(files::reopen(&path).unwrap().0.render(0, false), second);
        fs::write(&path, b"corrupt").unwrap();
        let (previous, recovered) = files::reopen(&path).unwrap();
        assert!(recovered);
        assert_eq!(previous.render(0, false), first);
        assert_ne!(second, doc.render(0, false));
    }

    #[test]
    fn export_uses_snapshot_and_cancelled_publication_preserves_files() {
        let path = folder("export").join("study.pwg");
        let mut worker = Background::new();
        let mut doc = Document::new(128, 64);
        mark(&mut doc, 20.);
        let expected = doc.render(0, true);
        let id = worker
            .submit(
                Action::Png {
                    sample: prowiggly_engine::FrameSample::legacy(0, true),
                },
                &doc,
                &path,
            )
            .unwrap();
        mark(&mut doc, 60.);
        let result = wait(&mut worker, 1).pop().unwrap();
        assert_eq!(result.id, id);
        assert!(result.result.is_ok(), "{result:?}");
        let png_path = path.with_extension("png");
        let existing = fs::read(&png_path).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(&existing));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (128, 64));
        assert_eq!(&pixels[..info.buffer_size()], expected.as_slice());

        // This simulates cancellation after expensive rendering/encoding passed.
        assert_eq!(
            files::publish_png(
                &png_path,
                &doc,
                prowiggly_engine::FrameSample::legacy(0, true),
                || Err("Cancelled".into())
            )
            .unwrap_err(),
            "Cancelled"
        );
        assert_eq!(fs::read(&png_path).unwrap(), existing);

        let dir = path.with_extension("frames");
        worker
            .submit(Action::Sequence { wiggle: true }, &doc, &path)
            .unwrap();
        assert!(wait(&mut worker, 1)[0].result.is_ok());
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            (doc.frames + 1) as usize
        );
        let previous = fs::read(dir.join("frame-000.png")).unwrap();
        worker
            .submit(Action::Sequence { wiggle: true }, &doc, &path)
            .unwrap();
        assert!(wait(&mut worker, 1)[0].result.is_err());
        assert_eq!(fs::read(dir.join("frame-000.png")).unwrap(), previous);
    }

    #[test]
    fn cancelled_job_skips_publication_and_reports_completion() {
        let path = folder("cancel").join("study.pwg");
        let mut worker = Background::new();
        let mut large = Document::new(1536, 1024);
        mark(&mut large, 20.);
        worker
            .submit(Action::Sequence { wiggle: true }, &large, &path)
            .unwrap();
        worker.submit(Action::Save, &large, &path).unwrap();
        worker.cancel_all();
        let outcomes = wait(&mut worker, 2);
        assert!(outcomes.iter().all(|r| r.result.is_err()), "{outcomes:?}");
        assert!(!path.exists());
        assert!(!path.with_extension("frames").exists());
    }

    #[test]
    fn cancelled_staging_keeps_published_checkpoint_and_no_partial_sequence() {
        let path = folder("before-publication").join("study.pwg");
        let doc = Document::new(128, 64);
        files::save(&path, &doc).unwrap();
        let previous = fs::read(&path).unwrap();
        let mut changed = doc.snapshot();
        mark(&mut changed, 20.);
        let checked = std::cell::Cell::new(0);
        let cancel_save = || {
            checked.set(checked.get() + 1);
            if checked.get() == 3 {
                Err("Cancelled".into())
            } else {
                Ok(())
            }
        };
        assert_eq!(
            files::save_guarded(&path, &changed, cancel_save).unwrap_err(),
            "Cancelled"
        );
        assert_eq!(fs::read(&path).unwrap(), previous);
        let checked = std::cell::Cell::new(0);
        let cancel_sequence = || {
            checked.set(checked.get() + 1);
            if checked.get() == 5 {
                Err("Cancelled".into())
            } else {
                Ok(())
            }
        };
        let output = path.with_extension("frames");
        assert_eq!(
            files::publish_sequence(&output, &changed, true, cancel_sequence).unwrap_err(),
            "Cancelled"
        );
        assert!(!output.exists());
        assert!(fs::read_dir(path.parent().unwrap()).unwrap().all(|file| {
            !file
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".pending-")
        }));
    }
}
