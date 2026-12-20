fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    // Windows N can run the editor without the optional Media Feature Pack.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-lib=delayimp");
        println!("cargo:rustc-link-arg=/DELAYLOAD:mfplat.dll");
        println!("cargo:rustc-link-arg=/DELAYLOAD:mfreadwrite.dll");
    }
    println!("cargo:rerun-if-changed=src/app.ico");
    println!("cargo:rerun-if-changed=app.rc");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("app.res");
    let rc = std::env::var_os("RC_PATH").unwrap_or_else(|| "rc.exe".into());
    let status = std::process::Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&out)
        .arg("app.rc")
        .status()
        .expect("Windows SDK resource compiler");
    assert!(status.success(), "Could not embed application resources");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
