# ProWiggly for iPhone and iPad

Development build for iOS and iPadOS 16 or later. This target uses the same Rust document, brush, animation, time-lapse and editing code as the Windows preview. The Apple app uses UIKit for Files, text rasterization and Pencil data, and AVFoundation for H.264 export.

## Test on your iPhone from Windows

Use the **ProWiggly-iOS-unsigned** artifact from a successful private Apple workflow. Extract the outer GitHub ZIP once and keep the IPA intact. The IPA is an unsigned ARM64 device build. It needs a personal development signature before iOS can launch it.

One option is [Sideloadly for Windows](https://sideloadly.io/), a third-party signing tool. Check its Windows requirements first. Connect and unlock your iPhone, trust the computer, select your device in Sideloadly, drop in the IPA and use the Apple ID signing option. Keep credentials local. Never post signing credentials in issues or chat. Enable Developer Mode under Settings → Privacy & Security and trust the developer under General → VPN & Device Management if prompted. Free provisioning expires after seven days. Refresh before expiry and back up documents before reinstalling.

In portrait, use the top bar to save, undo, redo or show layers and the timeline. Drag the two tracks above the brush bar to change size and opacity. Tap the wave in the brush bar to switch on wiggle. In landscape, tap the brush size for detailed controls.

Use the W menu → **Canvas texture** to choose fine paper, watercolor, kraft or linen. The texture sits on a locked shared background beneath the paint. **No texture** removes it and restores transparent areas. Undo and redo also work.

Use **Save to Photos** in the W menu for a PNG of the current frame. Grant add-only access when prompted. **Export artwork** also offers Photos for PNG, JPEG, GIF and MP4, and **Time-lapse** can save a replay directly to Photos. Save a PWG in Files to keep your layers editable.

## Run in Apple’s Simulator

Use an Apple Silicon Mac with Xcode and an installed iOS simulator runtime. Install XcodeGen and stable Rust, then run these commands from the repository root.

```sh
rustup target add aarch64-apple-ios-sim aarch64-apple-ios
cd ipad
xcodegen generate
open ProWiggly.xcodeproj
```

Select the ProWiggly scheme and an iPhone or iPad destination. Use Run to draw or Test to run the interaction tests. The simulator uses Core Animation and the CPU renderer by default. Devices request Metal with a CPU fallback if adapter setup fails. Set PROWIGGLY_CPU=1 in the Xcode scheme to force software presentation or PROWIGGLY_METAL=1 to try Metal in Simulator. Test Pencil pressure, tilt, palm rejection, latency and sustained memory use on real hardware.

A simulator build downloaded from the private Apple workflow runs only in an Apple Silicon simulator. Unzip the downloaded artifact and its inner ZIP, then drag ProWiggly.app onto a running simulator. A simulator app cannot be installed on a physical iPad.

## Run on your own Apple device

Choose an Apple development team under Signing & Capabilities and a bundle identifier registered to your team. Select your connected device as the destination and run the app from Xcode. Use Developer Mode on the device when requested by Xcode. Keep signing certificates and provisioning profiles outside Git.

## Drawing and files

Draw with a finger or Apple Pencil. Use two fingers to move, rotate or zoom the canvas. Tap the document control to create, open, save and export artwork. In portrait, the compact toolbars give access to painting tools, wiggle, brush size, opacity and color.

Save writes a PWG project under **Files → On My iPhone (or On My iPad) → ProWiggly**. Open uses Files and keeps a local working copy of imported PWG documents. Use the recent gallery to return to a saved project. Save As and exports select unused filenames to preserve existing files. Copy your work outside the app before uninstalling or resetting a simulator.

Time-lapse is local to this installation. Export the video before moving artwork. Recordings can include earlier, subsequently erased edits. Pause or clear them from the document menu.

The Apple workflow tests an iPhone by default. Choose the tablet option when running it manually to test iPad. It runs on the private `ipad` branch. It does not sign or distribute an App Store or TestFlight build.
