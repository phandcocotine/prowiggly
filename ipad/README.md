# ProWiggly for iPad

Development build for iPadOS 16 or later. This target uses the same Rust document, brush, animation, time-lapse and editing code as the Windows preview. The iPad app uses UIKit for Files, text rasterization and Pencil data, and AVFoundation for H.264 export.

## Run in Apple’s iPad Simulator

Use an Apple Silicon Mac with Xcode and an installed iOS simulator runtime. Install XcodeGen and stable Rust, then run these commands from the repository root.

```sh
rustup target add aarch64-apple-ios-sim aarch64-apple-ios
cd ipad
xcodegen generate
open ProWiggly.xcodeproj
```

Select the ProWiggly scheme and an iPad destination. Use Run to draw or Test to run the interaction tests. The simulator uses Core Animation and the CPU renderer by default. Devices request Metal with a CPU fallback if adapter setup fails. Set PROWIGGLY_CPU=1 in the Xcode scheme to force software presentation or PROWIGGLY_METAL=1 to try Metal in Simulator. Test Pencil pressure, tilt, palm rejection, latency and sustained memory use on real hardware.

A simulator build downloaded from the private iPad workflow runs only in an Apple Silicon iPad Simulator. Unzip the downloaded artifact and its inner ZIP, then drag ProWiggly.app onto a running simulator. A simulator app cannot be installed on a physical iPad.

## Run on your own iPad

Choose an Apple development team under Signing & Capabilities and a bundle identifier registered to your team. Select your connected iPad as the destination and run the app from Xcode. Use Developer Mode on the iPad when requested by Xcode. Keep signing certificates and provisioning profiles outside Git.

## Drawing and files

Draw with a finger or Apple Pencil. Use two fingers to move, rotate or zoom the canvas. Tap the document control to create, open, save and export artwork. In portrait, the compact toolbars give access to painting tools, wiggle, brush size, opacity and color.

Save writes a PWG project under **Files → On My iPad → ProWiggly**. Open uses Files and keeps a local working copy of imported PWG documents. Use the recent gallery to return to a saved project. Save As and exports select unused filenames to preserve existing files. Copy your work outside the app before uninstalling or resetting a simulator.

Time-lapse is local to this installation. Export the video before moving artwork. Recordings can include earlier, subsequently erased edits. Pause or clear them from the document menu.

The iPad workflow runs on the private `ipad` branch. It does not sign or distribute an App Store or TestFlight build.
