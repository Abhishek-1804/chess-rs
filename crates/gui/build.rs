//! Embeds the app icon in the Windows executable, so Explorer, the taskbar and the
//! Start menu show it. Nothing to do on other platforms.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "chess-rs");
        res.set("FileDescription", "chess-rs");
        if let Err(e) = res.compile() {
            // A missing resource compiler only costs the .exe its icon; don't fail the build.
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
}
