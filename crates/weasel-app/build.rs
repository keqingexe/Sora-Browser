fn main() {
    // Re-embed UI assets automatically whenever `ui/dist` is rebuilt.
    println!("cargo:rerun-if-changed=../../ui/dist");

    // Embed `$ORIGIN` RPATH on Linux so `weasel-app` always resolves bundled `libcef.so`
    // and companion CEF shared libraries from its own directory regardless of how it is
    // launched (.deb, .rpm, AppImage, portable .tar.gz, .desktop shortcut, or NewWindow).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
    }
}
