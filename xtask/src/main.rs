//! Native Windows and Linux distribution. A plain cargo build targets the application.
mod notices;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    env, fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use zip::{ZipWriter, write::SimpleFileOptions};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LINUX: bool = cfg!(all(
    target_os = "linux",
    target_arch = "x86_64",
    target_env = "gnu"
));
const TARGET: &str = if LINUX {
    "x86_64-unknown-linux-gnu"
} else {
    "x86_64-pc-windows-msvc"
};
const FILES: &[&str] = &[
    "LICENSE",
    "README.md",
    "CHANGELOG.md",
    "SECURITY.md",
    "CONTRIBUTING.md",
    "CODE_OF_CONDUCT.md",
    "docs/guide.md",
    "docs/troubleshooting.md",
    "docs/third-party.md",
    "docs/architecture.md",
    "docs/releasing.md",
    "docs/images/hosts.png",
];

fn run(command: &mut Command) -> Result<Vec<u8>> {
    let output = command.stderr(Stdio::inherit()).output()?;
    if !output.status.success() {
        return Err("build command failed".into());
    }
    Ok(output.stdout)
}

fn release_flags(root: &str, profile: &str) -> String {
    let mut flags = vec![format!("--remap-path-prefix={profile}=/user")];
    if let Ok(home) = env::var("CARGO_HOME")
        && !home.is_empty()
        && !Path::new(&home).starts_with(profile)
    {
        flags.push(format!("--remap-path-prefix={home}=/cargo"));
    }
    flags.push(format!("--remap-path-prefix={root}=/tuxshell"));
    flags.join("\x1f")
}

fn check_content(name: &str, bytes: &[u8], markers: &[String]) -> Result<()> {
    if bytes.is_empty() {
        return Err(format!("Empty file: {name}").into());
    }
    let data = bytes.to_ascii_lowercase();
    for marker in markers.iter().filter(|s| !s.is_empty()) {
        let marker = marker.to_ascii_lowercase();
        for form in [&marker, &marker.replace('\\', "/")] {
            let wide: Vec<u8> = form.encode_utf16().flat_map(u16::to_le_bytes).collect();
            if memchr::memmem::find(&data, form.as_bytes()).is_some()
                || memchr::memmem::find(&data, &wide).is_some()
            {
                return Err(format!("Possible local machine information in {name}").into());
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    if !LINUX
        && !cfg!(all(
            target_os = "windows",
            target_arch = "x86_64",
            target_env = "msvc"
        ))
    {
        return Err("Package on Windows x64 MSVC or Linux x86_64 GNU".into());
    }
    env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())?;
    let root = env::current_dir()?
        .into_os_string()
        .into_string()
        .map_err(|_| "Invalid checkout path")?;
    let profile = env::var(if LINUX { "HOME" } else { "USERPROFILE" })?;
    let cargo = || Command::new(env!("CARGO"));
    let graph: Value = serde_json::from_slice(&run(cargo().args([
        "metadata",
        "--locked",
        "--format-version",
        "1",
        "--filter-platform",
        TARGET,
    ]))?)?;
    let packages = graph["packages"]
        .as_array()
        .ok_or("Missing Cargo packages")?;
    let app = packages
        .iter()
        .find(|p| p["id"] == graph["resolve"]["root"])
        .ok_or("Missing root package")?;
    let version = app["version"].as_str().ok_or("Missing version")?;
    let repo = app["repository"].as_str().ok_or("Missing project URL")?;
    if env::var("GITHUB_REF_TYPE").as_deref() == Ok("tag")
        && env::var("GITHUB_REF_NAME")? != format!("v{version}")
    {
        return Err(format!("Expected tag v{version}").into());
    }

    let output = run(cargo()
        .env("CARGO_ENCODED_RUSTFLAGS", release_flags(&root, &profile))
        .args([
            "build",
            "--locked",
            "--release",
            "-p",
            "tuxshell",
            "--message-format=json-render-diagnostics",
        ]))?;
    let mut built = BTreeSet::new();
    let mut binary = None;
    for message in serde_json::Deserializer::from_slice(&output).into_iter::<Value>() {
        let msg = message?;
        if msg["reason"] != "compiler-artifact" {
            continue;
        }
        if msg["package_id"] == app["id"] {
            if let Some(exe) = msg["executable"].as_str() {
                binary = Some(PathBuf::from(exe));
            }
        } else {
            built.insert(
                msg["package_id"]
                    .as_str()
                    .ok_or("Missing package ID")?
                    .to_owned(),
            );
        }
    }
    let exe = fs::read(binary.ok_or("Missing TuxShell executable")?)?;
    if LINUX {
        if !exe.starts_with(b"\x7fELF\x02\x01") || exe.get(18..20) != Some(&[62, 0]) {
            return Err("Expected a Linux x86_64 executable".into());
        }
    } else if !exe.starts_with(b"MZ") {
        return Err("Expected a Windows executable".into());
    }
    let notices = notices::collect(packages, &built)?;
    let mut markers = if LINUX {
        vec![format!("{root}/src/"), format!("{profile}/.cargo/")]
    } else {
        vec![root, profile, r":\Users\".to_owned()]
    };
    markers.extend(
        ["COMPUTERNAME", "CARGO_HOME", "TEMP"]
            .into_iter()
            .filter(|_| !LINUX)
            .filter_map(|k| env::var(k).ok()),
    );
    let stage = tempfile::tempdir()?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, data: &[u8]| -> Result<()> {
        check_content(name, data, &markers)?;
        if LINUX {
            let path = stage.path().join("usr/share/doc/tuxshell").join(name);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, data)?;
            return Ok(());
        }
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )?;
        zip.write_all(data)?;
        Ok(())
    };
    for &file in FILES {
        if file.ends_with(".md") {
            let mut text = fs::read_to_string(file)?;
            for target in ["src/", "xtask/", "build.rs", "assets/", ".github/"] {
                text = text.replace(
                    &format!("](../{target}"),
                    &format!("]({repo}/blob/v{version}/{target}"),
                );
            }
            add(file, text.as_bytes())?;
        } else {
            add(file, &fs::read(file)?)?;
        }
    }
    add("THIRD-PARTY-NOTICES.txt", notices.as_bytes())?;
    if LINUX {
        check_content("tuxshell", &exe, &markers)?;
        fs::write(stage.path().join("tuxshell"), exe)?;
        run(Command::new("bash")
            .arg("packaging/linux.sh")
            .arg(stage.path())
            .arg(version))?;
        println!(
            "Built Linux packages in dist with notices for {} packages.",
            built.len()
        );
        return Ok(());
    }
    add("TuxShell.exe", &exe)?;
    let bytes = zip.finish()?.into_inner();
    let path = format!("dist/TuxShell-v{version}-windows-x64.zip");
    fs::create_dir_all("dist")?;
    fs::write("dist/TuxShell.exe", exe)?;
    fs::write(&path, bytes)?;
    println!("Built {path} with notices for {} packages.", built.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_paths_and_utf16_before_writing() {
        let markers = vec![r":\Users\".into(), "Example-PC".into()];
        assert!(check_content("test", b"D:/users/example", &markers).is_err());
        let mut wide = vec![1];
        wide.extend("EXAMPLE-pc".encode_utf16().flat_map(u16::to_le_bytes));
        assert!(check_content("test", &wide, &markers).is_err());
        assert!(check_content("test", b"normal content", &markers).is_ok());
    }
}
