//! Collect notices only for the crates that Cargo built for the application.
use super::{Result, Value};
use std::{
    collections::BTreeSet,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

fn license_files(dir: &Path, fonts: bool, files: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            license_files(&entry.path(), fonts, files)?;
        } else if kind.is_file() {
            let name = entry.file_name().to_string_lossy().to_ascii_uppercase();
            if matches!(
                name.split(['.', '-', '_']).next(),
                Some("LICENSE" | "LICENCE" | "COPYING" | "NOTICE" | "COPYRIGHT" | "OFL" | "UFL")
            ) || (fonts && name.ends_with(".TXT"))
            {
                files.push(entry.path());
            }
        }
    }
    Ok(())
}

fn directory(p: &Value) -> Result<&Path> {
    Path::new(p["manifest_path"].as_str().ok_or("Missing manifest")?)
        .parent()
        .ok_or_else(|| "Invalid manifest path".into())
}

pub fn collect(packages: &[Value], built: &BTreeSet<String>) -> Result<String> {
    let crates: Vec<_> = packages
        .iter()
        .filter(|p| p["id"].as_str().is_some_and(|id| built.contains(id)))
        .collect();
    if crates.len() != built.len() || built.is_empty() {
        return Err("Unresolved dependencies in build".into());
    }
    let shared = |name: &str| -> Result<PathBuf> {
        let p = crates
            .iter()
            .find(|p| p["name"] == name)
            .ok_or("Missing shared license")?;
        Ok(directory(p)?.join("LICENSE"))
    };
    let mut index = format!(
        "TuxShell Windows build | third-party software and notices\nCargo packages including build tools: {}\nBracketed numbers refer to the license texts following this index.\nBundled SQLite: https://sqlite.org/copyright.html\n",
        built.len()
    );
    let mut texts: Vec<String> = Vec::new();
    for p in &crates {
        let name = p["name"].as_str().ok_or("Missing crate name")?;
        let version = p["version"].as_str().ok_or("Missing crate version")?;
        let license = p["license"]
            .as_str()
            .ok_or_else(|| format!("Review license for {name}"))?;
        let fonts = name == "epaint_default_fonts";
        let mut files = Vec::new();
        license_files(directory(p)?, fonts, &mut files)?;
        files.sort();
        // Some crates publish a license expression without the workspace license file.
        if files.is_empty() || fonts {
            let source = match license {
                "BSL-1.0" => "error-code",
                "Apache-2.0" | "MIT OR Apache-2.0" | "Apache-2.0 OR MIT" => "ab_glyph",
                _ if fonts && license.contains("Apache-2.0") => "ab_glyph",
                _ => return Err(format!("Review missing license for {name} {version}").into()),
            };
            files.push(shared(source)?);
        }
        writeln!(
            index,
            "\n{name} {version} | {license}\nhttps://crates.io/crates/{name}/{version}"
        )?;
        for file in files {
            let text = fs::read_to_string(&file)?;
            let text = text.trim();
            if text.is_empty() {
                return Err(format!("Empty license for {name}").into());
            }
            let i = texts.iter().position(|v| v == text).unwrap_or_else(|| {
                texts.push(text.to_owned());
                texts.len() - 1
            });
            writeln!(
                index,
                "[{}] {}",
                i + 1,
                file.file_name().unwrap().to_string_lossy()
            )?;
        }
    }
    for (i, text) in texts.iter().enumerate() {
        writeln!(index, "\n=== [{}] ===\n{text}", i + 1)?;
    }
    Ok(index)
}
