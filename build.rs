use std::env;

fn main() {
    println!("cargo:rerun-if-changed=assets/TuxShell.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
            && env::var("PROFILE").as_deref() == Ok("release")
        {
            // Avoid embedding the local build time and debugger information.
            println!("cargo:rustc-link-arg-bin=tuxshell=/Brepro");
            println!("cargo:rustc-link-arg-bin=tuxshell=/DEBUG:NONE");
        }
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/TuxShell.ico");
        res.set("FileDescription", "TuxShell SSH client");
        res.set("ProductName", "TuxShell");
        res.compile().expect("Windows application icon");
    }
}
