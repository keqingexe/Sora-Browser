fn main() {
    println!("cargo:rerun-if-changed=../../ui/dist");
    println!("cargo:rerun-if-changed=../../ui/dist/index.html");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        // Embed RPATH=$ORIGIN so CEF renderer/GPU subprocesses ALWAYS resolve
        // libcef.so, libEGL.so, and libGLESv2.so from weasel-app's own directory
        // even when Linux/Debian strips LD_LIBRARY_PATH in Zygote/subprocesses.
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
        println!("cargo:rustc-link-arg=-Wl,--disable-new-dtags");
    }
}
