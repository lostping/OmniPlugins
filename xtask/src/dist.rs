//! Release packages: `cargo run -p xtask -- dist [--target TRIPLE]`.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, bail};
use sha2::{Digest, Sha256};

/// Plugins that are only useful on Windows (on other systems they only report UNKNOWN).
const WINDOWS_ONLY: [&str; 3] = ["check_eventlog", "check_perfcounter", "check_window"];

/// Plugins that are only useful on Linux.
const LINUX_ONLY: [&str; 1] = ["check_journal"];

/// Plugins for Windows and Linux.
const NOT_ON_MACOS: [&str; 1] = ["check_service"];

/// Binaries packed for `os`: the cross-platform ones plus those for this platform.
fn packaged_checks(os: &str) -> Vec<&'static str> {
    CHECKS
        .into_iter()
        .filter(|c| os == "windows" || !WINDOWS_ONLY.contains(c))
        .filter(|c| os == "linux" || !LINUX_ONLY.contains(c))
        .filter(|c| os != "macos" || !NOT_ON_MACOS.contains(c))
        .collect()
}

/// All plugin binaries.
pub const CHECKS: [&str; 10] = [
    "check_file",
    "check_filecontent",
    "check_disk",
    "check_process",
    "check_cluster",
    "check_service",
    "check_eventlog",
    "check_journal",
    "check_perfcounter",
    "check_window",
];

/// Documentation and configuration copied into every package (paths as in the repository,
/// so the links in README.md keep working).
fn doc_files(root: &Path) -> Vec<PathBuf> {
    let mut files = vec![
        PathBuf::from("README.md"),
        PathBuf::from("CHANGELOG.md"),
        PathBuf::from("LICENSE"),
        PathBuf::from("icinga2/omniplugins.conf"),
    ];
    files.extend(dir_files(root, "docs"));
    files.extend(dir_files(root, "docs/scenarios"));
    files.extend(dir_files(root, "assets/media"));
    files
}

/// Files directly in `dir` (relative to `root`), sorted.
fn dir_files(root: &Path, dir: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root.join(dir)) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| PathBuf::from(dir).join(e.file_name()))
        .collect();
    files.sort();
    files
}

/// What a package is built for.
#[derive(Debug, PartialEq, Eq)]
struct Platform {
    os: &'static str,
    arch: String,
}

impl Platform {
    fn host() -> Self {
        Self::new(std::env::consts::OS, std::env::consts::ARCH)
    }

    fn new(os: &'static str, arch: &str) -> Self {
        let arch = match arch {
            "x86_64" => "x64",
            "aarch64" => "arm64",
            other => other,
        };
        Self {
            os,
            arch: arch.to_owned(),
        }
    }

    /// From a target triple such as `aarch64-pc-windows-msvc`.
    fn from_triple(triple: &str) -> anyhow::Result<Self> {
        let arch = triple.split('-').next().unwrap_or_default();
        let os = if triple.contains("-windows-") {
            "windows"
        } else if triple.contains("-linux-") {
            "linux"
        } else if triple.ends_with("-apple-darwin") {
            "macos"
        } else {
            bail!("unsupported target {triple}");
        };
        Ok(Self::new(os, arch))
    }
}

fn target_dir(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from)
}

pub fn dist(root: &Path, args: &[String]) -> anyhow::Result<()> {
    let target = match args {
        [] => None,
        [option, triple] if option == "--target" => Some(triple.as_str()),
        _ => bail!("usage: cargo run -p xtask -- dist [--target TRIPLE]"),
    };
    let platform = target.map_or_else(|| Ok(Platform::host()), Platform::from_triple)?;
    let version = env!("CARGO_PKG_VERSION");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let status = Command::new(cargo)
        .current_dir(root)
        .args(["build", "--release", "--locked", "--workspace"])
        .args(["--exclude", "xtask"])
        .args(target.iter().flat_map(|t| ["--target", t]))
        .status()
        .context("cannot run cargo build")?;
    if !status.success() {
        bail!("cargo build failed");
    }

    let exe = if platform.os == "windows" { ".exe" } else { "" };
    let release = target_dir(root)
        .join(target.unwrap_or_default())
        .join("release");
    let name = format!("omniplugins-{version}-{}-{}", platform.os, platform.arch);
    let dist = root.join("dist");
    fs::create_dir_all(&dist)?;

    // (path inside the package, content)
    let mut entries: Vec<(String, Vec<u8>, bool)> = Vec::new();
    for check in packaged_checks(platform.os) {
        let file = release.join(format!("{check}{exe}"));
        let data = fs::read(&file).with_context(|| format!("missing {}", file.display()))?;
        entries.push((format!("{name}/bin/{check}{exe}"), data, true));
    }
    for doc in doc_files(root) {
        let data =
            fs::read(root.join(&doc)).with_context(|| format!("missing {}", doc.display()))?;
        let path = doc.to_string_lossy().replace('\\', "/");
        entries.push((format!("{name}/{path}"), data, false));
    }

    let package = if platform.os == "windows" {
        let path = dist.join(format!("{name}.zip"));
        write_zip(&path, &entries)?;
        path
    } else {
        let path = dist.join(format!("{name}.tar.gz"));
        write_tar_gz(&path, &entries)?;
        path
    };

    let data = fs::read(&package)?;
    let file_name = package
        .file_name()
        .context("package name")?
        .to_string_lossy()
        .into_owned();
    let hash = hex(&Sha256::digest(&data));
    fs::write(
        dist.join(format!("{file_name}.sha256")),
        format!("{hash}  {file_name}\n"),
    )?;
    println!(
        "{} ({} bytes)\nsha256 {hash}",
        package.display(),
        data.len()
    );
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn write_zip(path: &Path, entries: &[(String, Vec<u8>, bool)]) -> anyhow::Result<()> {
    use zip::write::SimpleFileOptions;
    let mut zip = zip::ZipWriter::new(fs::File::create(path)?);
    for (name, data, executable) in entries {
        let mode = if *executable { 0o755 } else { 0o644 };
        let options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(mode);
        zip.start_file(name.as_str(), options)?;
        zip.write_all(data)?;
    }
    zip.finish()?;
    Ok(())
}

fn write_tar_gz(path: &Path, entries: &[(String, Vec<u8>, bool)]) -> anyhow::Result<()> {
    let gz = flate2::write::GzEncoder::new(fs::File::create(path)?, flate2::Compression::best());
    let mut tar = tar::Builder::new(gz);
    let mtime = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for (name, data, executable) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(if *executable { 0o755 } else { 0o644 });
        header.set_mtime(mtime);
        header.set_cksum();
        tar.append_data(&mut header, name, data.as_slice())?;
    }
    tar.into_inner()?.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_encoding() {
        assert_eq!(hex(&[0x00, 0xab, 0xff]), "00abff");
    }

    #[test]
    fn platforms() {
        let p = |t| {
            Platform::from_triple(t)
                .map_or_else(|_| "?".to_owned(), |p| p.os.to_owned() + "-" + &p.arch)
        };
        assert_eq!(p("x86_64-pc-windows-msvc"), "windows-x64");
        assert_eq!(p("aarch64-pc-windows-msvc"), "windows-arm64");
        assert_eq!(p("aarch64-unknown-linux-musl"), "linux-arm64");
        assert_eq!(p("x86_64-apple-darwin"), "macos-x64");
        assert_eq!(p("wasm32-unknown-unknown"), "?");
    }

    #[test]
    fn checks_per_platform() {
        assert_eq!(packaged_checks("windows").len(), 9);
        assert_eq!(packaged_checks("linux").len(), 7);
        assert_eq!(packaged_checks("macos").len(), 5);
    }

    #[test]
    fn package_contains_all_docs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or(Path::new("."));
        let files = doc_files(root);
        for f in &files {
            assert!(root.join(f).exists(), "{} is missing", f.display());
        }
        for c in CHECKS {
            let doc = PathBuf::from(format!("docs/{c}.md"));
            assert!(files.contains(&doc), "{} is not packaged", doc.display());
        }
    }
}
