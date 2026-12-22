# ProWiggly

ProWiggly is a Windows painting app for drawings that move. Mix still paint and animated strokes on the same layer, or draw individual frames on a timeline. Each wiggly stroke has three repeatable poses and its own speed, phase, intensity and playback order.

**[Download the Windows x64 preview](https://github.com/phandcocotine/prowiggly/releases/download/v0.1.0-preview.2/ProWiggly-v0.1.0-preview.2-Windows-x64.zip)** · [All releases](https://github.com/phandcocotine/prowiggly/releases) · [Report a problem](https://github.com/phandcocotine/prowiggly/issues)

## Download and run

1. Open [the release page](https://github.com/phandcocotine/prowiggly/releases/tag/v0.1.0-preview.2). While this repository is private, sign in with an account that has access.
2. Under **Assets**, download **ProWiggly-v0.1.0-preview.2-Windows-x64.zip**. GitHub’s automatic source archives are for developers.
3. Right-click the ZIP, choose **Extract All**, and open **ProWiggly.exe**. The ZIP contains the application, this guide, the license and third-party notices. You can run it without installing Rust, Git or FFmpeg.
4. This preview is unsigned. Before opening it, you can compare the ZIP’s SHA-256 digest with the checksum on the release page. In PowerShell, run the following in your downloads folder.

```powershell
Get-FileHash .\ProWiggly-v0.1.0-preview.2-Windows-x64.zip -Algorithm SHA256
```

Use 64-bit Windows 10 or 11 with an up-to-date graphics driver. DirectX 12 is the default. If the canvas fails to display, try `.\ProWiggly.exe --backend vulkan` or `.\ProWiggly.exe --backend cpu` from the extracted folder. The CPU fallback still uses OpenGL for the window.

## Make a moving drawing

1. Press **Ctrl+N** to create artwork. Set the size and background. Start with a small canvas while you explore.
2. Press **J** to choose a brush and **C** to pick a color. Draw with an ordinary brush first.
3. Press **U** to enable wiggle for new strokes on a regular paint layer. Draw another mark and watch it move. **W** pauses or resumes live wiggle preview. The artwork keeps its motion settings.
4. For hand-drawn animation, press **F6** to expand the timeline. Add or duplicate a frame, draw a change and use **Shift+Space** to play. Wiggle poses never add frames to the timeline.
5. Save the editable **.pwg** original with **Ctrl+S**. Use **Ctrl+Shift+S** to save under another name. The W beside the document title opens the file menu and recent artwork gallery.
6. Click the **W** beside the document title and choose **Canvas texture**. Choose Fine paper, Watercolor, Kraft paper or Linen canvas before drawing. Light marks skip the surface valleys. More pressure and extra passes fill them in. Turn off **Show paper background** to paint textured marks on transparency. **No texture** returns new strokes to a smooth surface. Existing strokes keep their original grain, including animated marks. Save a PWG to keep layers editable.
7. Choose **W → Save to Pictures** for a PNG of the current frame. Copies go to **Pictures → ProWiggly**. Repeat exports get numbered filenames. **Export artwork** and **Time-lapse** offer the same destination for other formats.
8. Press **Ctrl+Shift+E** to preview an export. Use PNG for a still image, GIF or APNG for a loop, or MP4 for video. Toggle wiggle in the export settings independently of live preview.

## Watch your painting take shape

Time-lapse recording starts automatically. Open the **document title → Time-lapse** or press **Ctrl+K** and search for **Time-lapse**. Play or scrub the recording, pick 4, 8, 12 or 24 edits per second, then choose **Export MP4** and a new filename. The video ends with a one-second hold. Use **Export artwork** instead for animated brush playback and timeline movies.

- Only the visible canvas is sampled after edits. The recording skips idle time, menus and pointer movement. Rapid edits may be combined. Transparent areas appear white in the video.
- **Privacy**. Earlier frames may show artwork you later hide or erase. Turn off **Record new edits automatically** to pause recording across documents. Any work still visible when you resume can appear in future frames. **Clear recording** permanently removes this document’s current local recording. It leaves artwork and separately exported files alone.
- Save the PWG to keep recording history on this PC. ProWiggly stores it separately in `%LOCALAPPDATA%\ProWiggly\Timelapses`, matched to the saved file’s location and contents. Sharing a PWG alone, moving it, or opening it on another computer does not transfer the recording. Export a video before moving a project. Save As can leave a separate recording for the original file.
- The preview stores up to 1,200 compressed images or 48 MiB per recording, with a maximum long edge of 1,280 pixels. Older edits are sampled less often as the recording fills. Recovery snapshots keep their own local history.

## Painting shortcuts

| Action | Shortcut |
| --- | --- |
| Paint or switch to the round eraser | **B** or **E** |
| Adjust size over the canvas | **Ctrl + wheel**, **Ctrl + right-drag** horizontally, or **[** and **]** |
| Adjust paint opacity or eraser strength | **Ctrl + Shift + wheel** or **Ctrl + Shift + right-drag** |
| Cancel a size or strength drag | **Esc** |
| Open settings for the active brush or eraser | **U** |
| Edit a brush in Brush Studio | **Shift+U** |
| Open the radial brush loadout | **R**. Click **Sidebar** in the center to float the list |
| Open QuickMenu | **Q** |
| Open the Tool Shelf or Tool Wheel | **Shift+T** or **T** |
| Select, transform, or fill | **Shift+S**, **Ctrl+T**, or **G** |
| Undo or redo | **Ctrl+Z** or **Ctrl+Shift+Z** |
| Find a command or view shortcuts | **Ctrl+K** or **F1** |
| Open preferences | **Ctrl+,** |

The round eraser has its own size, strength and softness. Choose **Full erase** in its settings for a hard edge at full strength. Returning to paint restores the previous brush. ProWiggly remembers the brush, color, eraser settings and timeline visibility.

On touch screens, pinch to zoom and use two fingers to pan or rotate. Tap with two fingers to undo or three to redo. Hold two fingers for QuickMenu or three for brush loadouts. Customize touch gestures in Settings. Pen and touch behavior may vary by hardware.

## Files, recovery and preview limits

- Keep backups of important artwork. After an interrupted session, the recovery prompt can restore an unsaved copy. Local settings, brushes, recovery files and diagnostics live in `%LOCALAPPDATA%\ProWiggly`. Older portable installations may keep `workspace-v1.json` beside the executable.
- Canvas sides are limited to 4096 pixels. Painting uses 8-bit RGB channels. Dense animation, large masks and complex vector artwork may be slower. Extremely long strokes can continue in segments grouped under one undo. Taper can change when the stroke finishes.
- Procreate brush import maps supported settings and previews substitutions. Some presets, including dual brushes, cannot be imported. PSD exchange supports a subset of layered PSD files. SVG exchange covers static paths. Keep the PWG and source files for editable motion and unsupported features.
- MP4 uses Windows Media Foundation and requires even pixel dimensions and an opaque background. Windows N editions may require the Media Feature Pack. If the local encoder rejects a size, use a smaller size or export an image sequence.
- This is an early preview. Pen pressure and tilt, palm rejection, screen readers and physical color reproduction still need wider device testing.

## Build from source

Use an x64 Windows developer shell with a current stable Rust MSVC toolchain, Visual Studio C++ Build Tools, the Windows SDK and Git. The SDK resource compiler `rc.exe` must be on PATH or specified through `RC_PATH`. Cargo downloads the locked dependencies on the first build.

```powershell
git clone https://github.com/phandcocotine/prowiggly.git
Set-Location prowiggly
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target'
cargo run --locked --manifest-path native/Cargo.toml
```

The repository uses three Cargo manifests.

| Directory | Role |
| --- | --- |
| `engine/` | Portable document model, brush recipes, compositing, vectors, animation, history and file validation |
| `gpu/` | Direct wgpu presentation, tile caching, shaders and hardware tests |
| `native/` | Windows workspace, input, dialogs, recovery, brush exchange and media export |

### Run tests

The native codec tests use FFmpeg on PATH as an independent decoder. Four opt-in interchange tests require external fixtures that are excluded from this repository. Use isolated preferences so test runs do not affect your workspace.

```powershell
$env:PROWIGGLY_PREFS = Join-Path $PWD 'target\test-workspace.json'
cargo test --locked --release --manifest-path engine/Cargo.toml --tests
cargo test --locked --release --manifest-path native/Cargo.toml -- --test-threads=1
# Run the hardware suite on a machine with a DirectX 12 adapter.
$env:PROWIGGLY_TEST_BACKEND = 'dx12'
cargo test --locked --release --manifest-path gpu/Cargo.toml --test gpu -- --test-threads=1
```

### Make a portable build

From the same shell with `CARGO_TARGET_DIR` set as above, run the following command.

```powershell
cargo rustc --release --locked --manifest-path native/Cargo.toml --bin ProWiggly -- -C target-feature=+crt-static -C strip=symbols
```

The executable is `target\release\ProWiggly.exe`. Package it with `README.md`, `LICENSE` and `THIRD-PARTY-NOTICES.txt`. Refresh notices if dependencies change. The [Windows workflow](.github/workflows/windows.yml) runs the model and native tests and produces a downloadable build artifact.

## Feedback and license

When reporting a problem, include your Windows version, GPU, input device and steps to reproduce it. Remove private paths from logs and share only files you have permission to distribute.

ProWiggly is available under the [MIT License](LICENSE). Bundled third-party software and fonts retain their [own terms](THIRD-PARTY-NOTICES.txt).
