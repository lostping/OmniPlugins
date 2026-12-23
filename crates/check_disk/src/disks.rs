//! Disk records, selection and normalisation (independent of `sysinfo` for testability).

use omni_core::{MatchMode, Matcher, MatcherError};

/// One mounted filesystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    /// Mount point (`C:\`, `/var`).
    pub mount: String,
    /// Filesystem type in lower case (`ntfs`, `ext4`, `nfs4`).
    pub fs: String,
    pub total: u64,
    /// Space in use. On Unix without the root-reserved blocks (like `df`).
    pub used: u64,
    /// Space available to unprivileged users.
    pub available: u64,
    pub removable: bool,
}

impl Disk {
    /// Base for percentages: `used + available` (like `df`; equals `total` on Windows).
    pub fn usable(&self) -> u64 {
        self.used.saturating_add(self.available)
    }
}

/// Filesystems that never hold user data.
const PSEUDO_FS: &[&str] = &[
    "autofs",
    "binfmt_misc",
    "bpf",
    "cgroup",
    "cgroup2",
    "configfs",
    "debugfs",
    "devfs",
    "devpts",
    "devtmpfs",
    "efivarfs",
    "fusectl",
    "hugetlbfs",
    "mqueue",
    "nsfs",
    "overlay",
    "proc",
    "pstore",
    "ramfs",
    "rpc_pipefs",
    "securityfs",
    "squashfs",
    "sysfs",
    "tmpfs",
    "tracefs",
    "nullfs",
    "fdesc",
];

/// Network filesystems.
const NETWORK_FS: &[&str] = &[
    "nfs",
    "nfs4",
    "cifs",
    "smbfs",
    "smb3",
    "sshfs",
    "fuse.sshfs",
    "9p",
    "afs",
    "davfs",
    "webdav",
];

/// `true` for filesystems that are checked without an explicit `--disk`.
pub fn is_local_data_fs(d: &Disk) -> bool {
    let fs = d.fs.as_str();
    !d.removable
        && d.total > 0
        && !PSEUDO_FS.contains(&fs)
        && !NETWORK_FS.contains(&fs)
        && !fs.starts_with("fuse.")
        && !matches!(fs, "iso9660" | "udf")
}

/// Normalises a mount point or `--disk` value for exact comparison:
/// `c`, `C:`, `c:\` → `C:\`; `/var/` → `/var`.
pub fn normalize(s: &str) -> String {
    let t = s.trim();
    let b = t.as_bytes();
    let drive = match b {
        [l] | [l, b':'] | [l, b':', b'\\' | b'/'] if l.is_ascii_alphabetic() => Some(*l),
        _ => None,
    };
    if let Some(l) = drive {
        return format!("{}:\\", char::from(l.to_ascii_uppercase()));
    }
    if t.len() > 1 {
        t.trim_end_matches(['/', '\\']).to_owned()
    } else {
        t.to_owned()
    }
}

/// Matches `--disk`/`--exclude` patterns against mount points.
#[derive(Debug)]
pub struct DiskPattern {
    raw: String,
    exact: Option<String>,
    matcher: Option<Matcher>,
}

impl DiskPattern {
    pub fn new(pattern: &str, mode: MatchMode) -> Result<Self, MatcherError> {
        Ok(if mode == MatchMode::Exact {
            Self {
                raw: pattern.to_owned(),
                exact: Some(normalize(pattern)),
                matcher: None,
            }
        } else {
            // mount points on Windows are case-insensitive, on Unix they are not
            let m = Matcher::new(pattern, mode, !cfg!(windows))?;
            Self {
                raw: pattern.to_owned(),
                exact: None,
                matcher: Some(m),
            }
        })
    }

    pub fn is_match(&self, d: &Disk) -> bool {
        match (&self.exact, &self.matcher) {
            (Some(e), _) => {
                let m = normalize(&d.mount);
                if cfg!(windows) {
                    m.eq_ignore_ascii_case(e)
                } else {
                    m == *e
                }
            }
            (None, Some(m)) => m.is_match(&d.mount),
            (None, None) => false,
        }
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }
}

/// Result of [`select`].
#[derive(Debug, Default)]
pub struct Selection {
    pub disks: Vec<Disk>,
    /// `--disk` patterns that matched nothing.
    pub not_found: Vec<String>,
}

/// Picks the disks to check.
///
/// - With `include` patterns: every disk matching one of them (any filesystem type).
/// - Without: all local data filesystems (`all_fs` = every filesystem).
/// - Then `fs_types` (if given) and `exclude` are applied; duplicates are removed.
pub fn select(
    all: &[Disk],
    include: &[DiskPattern],
    exclude: &[DiskPattern],
    fs_types: &[String],
    all_fs: bool,
) -> Selection {
    let mut sel = Selection::default();
    let mut candidates: Vec<&Disk> = if include.is_empty() {
        all.iter()
            .filter(|d| all_fs || is_local_data_fs(d))
            .collect()
    } else {
        for p in include {
            if !all.iter().any(|d| p.is_match(d)) {
                sel.not_found.push(p.raw().to_owned());
            }
        }
        all.iter()
            .filter(|d| include.iter().any(|p| p.is_match(d)))
            .collect()
    };
    if !fs_types.is_empty() {
        candidates.retain(|d| fs_types.iter().any(|t| t.eq_ignore_ascii_case(&d.fs)));
    }
    candidates.retain(|d| !exclude.iter().any(|p| p.is_match(d)));
    for d in candidates {
        if !sel.disks.iter().any(|x| x.mount == d.mount) {
            sel.disks.push(d.clone());
        }
    }
    sel
}

/// Reads the mounted filesystems via `sysinfo`.
pub fn read_disks() -> anyhow::Result<Vec<Disk>> {
    let disks = sysinfo::Disks::new_with_refreshed_list()
        .map_err(|e| anyhow::anyhow!("cannot read disk list: {e}"))?;
    Ok(disks
        .iter()
        // containers bind-mount single files (/etc/hostname); those are not disks
        .filter(|d| !d.mount_point().is_file())
        .map(|d| {
            let disk = Disk {
                mount: d.mount_point().to_string_lossy().into_owned(),
                fs: d.file_system().to_string_lossy().to_ascii_lowercase(),
                total: d.total_space(),
                used: d.total_space().saturating_sub(d.available_space()),
                available: d.available_space(),
                removable: d.is_removable(),
            };
            #[cfg(unix)]
            let disk = refine_with_statvfs(disk);
            disk
        })
        .collect())
}

/// Uses `statvfs` so that blocks reserved for root count neither as used nor as available,
/// which gives the same numbers as `df`. Keeps the `sysinfo` values if the call fails.
#[cfg(unix)]
#[allow(clippy::unnecessary_cast, clippy::cast_lossless)] // statvfs field types differ between Unix systems
fn refine_with_statvfs(mut disk: Disk) -> Disk {
    let Ok(st) = nix::sys::statvfs::statvfs(disk.mount.as_str()) else {
        return disk;
    };
    let frsize = match st.fragment_size() as u64 {
        0 => st.block_size() as u64,
        n => n,
    };
    let blocks = st.blocks() as u64;
    disk.total = blocks.saturating_mul(frsize);
    disk.used = blocks
        .saturating_sub(st.blocks_free() as u64)
        .saturating_mul(frsize);
    disk.available = (st.blocks_available() as u64).saturating_mul(frsize);
    disk
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn disk(mount: &str, fs: &str) -> Disk {
        Disk {
            mount: mount.into(),
            fs: fs.into(),
            total: 100,
            used: 60,
            available: 40,
            removable: false,
        }
    }

    fn pats(list: &[&str], mode: MatchMode) -> Vec<DiskPattern> {
        list.iter()
            .map(|p| DiskPattern::new(p, mode).unwrap())
            .collect()
    }

    #[test]
    fn normalisation() {
        assert_eq!(normalize("c"), "C:\\");
        assert_eq!(normalize("C:"), "C:\\");
        assert_eq!(normalize("c:\\"), "C:\\");
        assert_eq!(normalize("d:/"), "D:\\");
        assert_eq!(normalize("/var/"), "/var");
        assert_eq!(normalize("/"), "/");
        assert_eq!(normalize("/mnt/data"), "/mnt/data");
        assert_eq!(normalize("cd"), "cd");
    }

    #[test]
    fn exact_drive_letters() {
        let d = disk("C:\\", "ntfs");
        for p in ["C:", "c", "C:\\"] {
            let pat = DiskPattern::new(p, MatchMode::Exact).unwrap();
            assert!(pat.is_match(&d), "{p} must match C:\\");
        }
        let root = disk("/", "ext4");
        assert!(
            DiskPattern::new("/", MatchMode::Exact)
                .unwrap()
                .is_match(&root)
        );
        assert!(
            !DiskPattern::new("/var", MatchMode::Exact)
                .unwrap()
                .is_match(&root)
        );
    }

    #[test]
    fn default_selection_skips_pseudo_network_removable() {
        let mut usb = disk("/media/usb", "vfat");
        usb.removable = true;
        let mut empty = disk("/mnt/empty", "ext4");
        empty.total = 0;
        let all = vec![
            disk("/", "ext4"),
            disk("/dev/shm", "tmpfs"),
            disk("/snap/core", "squashfs"),
            disk("/mnt/nas", "nfs4"),
            disk("/run/user/1000/doc", "fuse.portal"),
            usb,
            empty,
            disk("/data", "xfs"),
        ];
        let s = select(&all, &[], &[], &[], false);
        let mounts: Vec<_> = s.disks.iter().map(|d| d.mount.as_str()).collect();
        assert_eq!(mounts, ["/", "/data"]);
        assert_eq!(select(&all, &[], &[], &[], true).disks.len(), all.len());
    }

    #[test]
    fn explicit_disk_includes_any_fs_and_reports_missing() {
        let all = vec![disk("/", "ext4"), disk("/mnt/nas", "nfs4")];
        let s = select(
            &all,
            &pats(&["/mnt/nas", "/backup"], MatchMode::Exact),
            &[],
            &[],
            false,
        );
        assert_eq!(s.disks.len(), 1);
        assert_eq!(s.disks[0].mount, "/mnt/nas");
        assert_eq!(s.not_found, ["/backup"]);
    }

    #[test]
    fn exclude_fs_types_glob_and_duplicates() {
        let all = vec![
            disk("/", "ext4"),
            disk("/boot", "ext4"),
            disk("/data", "xfs"),
            disk("/data", "xfs"),
        ];
        let s = select(&all, &[], &pats(&["/boot"], MatchMode::Exact), &[], false);
        assert_eq!(s.disks.len(), 2);
        let s = select(&all, &[], &[], &["XFS".into()], false);
        assert_eq!(s.disks.len(), 1);
        let s = select(&all, &pats(&["/*"], MatchMode::Glob), &[], &[], false);
        assert_eq!(s.disks.len(), 3);
    }
}
