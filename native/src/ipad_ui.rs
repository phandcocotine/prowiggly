impl App {
    pub(super) fn ipad_tick(&mut self, ctx: &Context) {
        use crate::ipad;
        if ipad::suspended() {
            self.ws.persist(true);
            if let Some(r) = &mut self.desk.recovery {
                r.due = Instant::now()
            }
        }
        if !ipad::pending() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(50));
        let Some((task, first, error)) = ipad::ready() else {
            return;
        };
        if let Some(e) = error {
            self.file_error(e)
        } else if task == "name" {
            let after = self.desk.ipad_after.take();
            let file =
                first.map(|name| ipad::destination(&format!("{}.pwg", name.display()), "pwg"));
            self.submit_save(Ok(file), after)
        } else if let Some(path) = first {
            match task {
                "grain" | "tip" => {
                    if let Some(e) = self.ws.editor.as_mut() {
                        e.error = e
                            .load_texture(task == "grain", &path)
                            .err()
                            .unwrap_or_default()
                    }
                }
                "open" if ext(&path) == "pwg" => {
                    // The Files picker returns an ephemeral copy. Reuse the local original
                    // only if its bytes still match. Otherwise keep a separate, named copy.
                    match ipad::keep_artwork(&path) {
                        Ok(local) => self.request_change(Intent::Open(local)),
                        Err(error) => self.file_error(error),
                    }
                }
                "icc" => {
                    if let Err(e) = self.color.set_printer(&path) {
                        self.file_error(e)
                    }
                }
                "reference" => {
                    ipad::purpose("reference");
                    self.run(task, ctx)
                }
                _ => self.run(task, ctx),
            }
        }
        ipad::clear()
    }
}
