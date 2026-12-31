//! Finds the drives and how full each one is.

use crate::mounts::{self, Mount};
use std::process::Command;

#[derive(Debug, Clone, PartialEq)]
pub struct Drive {
    pub name: String,
    pub path: String,
    pub zfs: bool,
    pub used: u64,
    pub free: u64,
}

impl Drive {
    pub fn percent(&self) -> u8 {
        let total = self.used + self.free;
        if total == 0 { 0 } else { (self.used as f64 * 100.0 / total as f64).round() as u8 }
    }

    pub fn summary(&self) -> String {
        format!("{} ({})  {} free of {}, {}% full", self.path, self.name, size(self.free), size(self.used + self.free), self.percent())
    }
}

/// What identifies a drive: the ZFS pool, or the partition
pub fn key(m: &Mount) -> String {
    if m.zfs { m.source.split('/').next().unwrap_or_default().to_string() } else { m.source.clone() }
}

/// One entry per ZFS pool or partition, at its topmost folder.
pub fn pick(mounts: Vec<Mount>) -> Vec<(String, Mount)> {
    let mut found: Vec<(String, Mount)> = Vec::new();
    for m in mounts.into_iter().filter(|m| m.local) {
        if m.path == "/efi" || m.path == "/boot" || m.path.starts_with("/boot/") {
            continue;
        }
        let key = key(&m);
        match found.iter_mut().find(|(k, _)| *k == key) {
            Some((_, old)) => if m.path.len() < old.path.len() { *old = m },
            None => found.push((key, m)),
        }
    }
    found.sort_by(|a, b| a.1.path.cmp(&b.1.path));
    found
}

pub fn scan() -> Vec<Drive> {
    pick(mounts::all())
        .into_iter()
        .filter_map(|(key, m)| {
            let (used, free) = if m.zfs { pool_space(&key) } else { None }.or_else(|| fs_space(&m.path))?;
            let name = key.rsplit('/').next().unwrap_or(&key).to_string();
            Some(Drive { name, path: m.path, zfs: m.zfs, used, free })
        })
        .collect()
}

/// A ZFS folder only reports its own dataset, so ask for the whole pool.
fn pool_space(pool: &str) -> Option<(u64, u64)> {
    let out = Command::new("zfs").args(["list", "-Hp", "-o", "used,available", pool]).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let mut n = text.split_whitespace().map(|v| v.parse::<u64>());
    Some((n.next()?.ok()?, n.next()?.ok()?))
}

fn fs_space(path: &str) -> Option<(u64, u64)> {
    let s = rustix::fs::statvfs(path).ok()?;
    Some(((s.f_blocks - s.f_bfree) * s.f_frsize, s.f_bavail * s.f_frsize))
}

fn size(bytes: u64) -> String {
    let gb = bytes as f64 / 1073741824.0;
    if gb >= 1024.0 { format!("{:.1} TB", gb / 1024.0) } else if gb >= 10.0 { format!("{gb:.0} GB") } else { format!("{gb:.1} GB") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_per_drive_at_the_top_folder() {
        let m = mounts::parse(
            "zroot/ROOT/arch / zfs rw 0 0\nzroot/home /home zfs rw 0 0\nzdata/nextcloud /data/nextcloud zfs rw 0 0\n\
             zdata /data zfs rw 0 0\n/dev/nvme1n1p1 /boot/efi vfat rw 0 0\nmusk:/x /mnt/musk nfs4 rw 0 0\n\
             /dev/sda1 /run/media/alvaro/My\\040Stick exfat rw 0 0\nproc /proc proc rw 0 0",
        );
        let got: Vec<_> = pick(m).into_iter().map(|(k, m)| (k, m.path)).collect();
        assert_eq!(got, [
            ("zroot".into(), "/".into()),
            ("zdata".into(), "/data".into()),
            ("/dev/sda1".into(), "/run/media/alvaro/My Stick".to_string()),
        ]);
    }

    #[test]
    fn percent() {
        let d = |used, free| Drive { name: "x".into(), path: "/".into(), zfs: false, used, free }.percent();
        assert_eq!((d(0, 0), d(1, 3), d(5, 0)), (0, 25, 100));
    }
}
