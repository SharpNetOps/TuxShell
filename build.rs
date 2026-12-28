use std::env;

fn main() {
    #[cfg(target_os = "linux")]
    {
        println!("cargo:rerun-if-changed=src/vault/secret.c");
        let secret = pkg_config::Config::new()
            .atleast_version("0.19")
            .probe("libsecret-1")
            .expect("Install the libsecret development headers");
        cc::Build::new()
            .includes(secret.include_paths)
            .file("src/vault/secret.c")
            .compile("tuxshell_secret");
    }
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
