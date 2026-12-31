//! The right-click menu, read from ~/.config/drive-gauge/menu.conf each time it opens.

use crate::drives::{self, Drive};
use crate::mounts::{self, Mount};
use std::path::{Path, PathBuf};
use std::process::Command;

const DEFAULT: &str = include_str!("../data/menu.conf");

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind { App, Terminal, Report }

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub title: String,
    pub kind: Kind,
    /// The command with the drive filled in, for `sh`
    pub run: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Line { Entry(Entry), Divider }

impl Entry {
    pub fn command(&self) -> Command {
        let script = match self.kind {
            Kind::Report => format!("{}\necho; printf 'Press Enter to close. '; read -r _", self.run),
            _ => self.run.clone(),
        };
        let mut c = match self.kind {
            Kind::App => Command::new("sh"),
            _ => { let mut c = Command::new("cosmic-term"); c.args(["-e", "sh"]); c }
        };
        c.arg("-c").arg(script);
        c
    }
}

pub fn file() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("drive-gauge/menu.conf"))
}

/// Reads the menu for this drive. The first time, it writes the standard menu file.
pub fn load(drive: &Drive) -> Result<Vec<Line>, String> {
    let file = file().ok_or("No home folder")?;
    if !file.exists() {
        file.parent().map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&file, DEFAULT))
            .map_err(|e| format!("Can't write {}: {e}", file.display()))?;
    }
    let text = std::fs::read_to_string(&file).map_err(|e| format!("Can't read {}: {e}", file.display()))?;
    parse(&text, drive, &mounts::all(), installed)
}

fn parse(text: &str, drive: &Drive, mounts: &[Mount], installed: impl Fn(&str) -> bool) -> Result<Vec<Line>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().map(str::trim).enumerate() {
        if line.is_empty() || line.starts_with('#') { continue }
        if line == "---" {
            if matches!(out.last(), Some(Line::Entry(_))) { out.push(Line::Divider) }
            continue;
        }
        let mut part = line.splitn(3, '|').map(str::trim);
        let (Some(title), Some(kind), Some(run)) = (part.next(), part.next(), part.next()) else {
            return Err(format!("menu.conf line {}: needs Title | kind | command", n + 1));
        };
        let kind = match kind {
            "app" => Kind::App,
            "terminal" => Kind::Terminal,
            "report" => Kind::Report,
            k => return Err(format!("menu.conf line {}: unknown kind \"{k}\"", n + 1)),
        };
        if (run.contains("{pool}") && !drive.zfs) || !installed(program(run)) { continue }
        out.push(Line::Entry(Entry { title: title.into(), kind, run: fill(run, drive, mounts) }));
    }
    if out.last() == Some(&Line::Divider) { out.pop(); }
    Ok(out)
}

/// The program that matters: the first word after any `&&` and `sudo`
fn program(run: &str) -> &str {
    let last = if run.starts_with("sudo ") { run } else { run.rsplit("&&").next().unwrap_or(run) };
    last.split_whitespace().find(|w| *w != "sudo" && *w != "exec").unwrap_or_default()
}

fn installed(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

/// Every folder inside this drive that belongs to something else: other drives, network shares, /proc...
fn others<'a>(drive: &Drive, mounts: &'a [Mount]) -> Vec<&'a str> {
    let top = Path::new(&drive.path);
    let same = mounts.iter().rev().find(|m| m.path == drive.path).map(drives::key);
    let mut all: Vec<&str> = mounts.iter()
        .filter(|m| m.path != drive.path && Path::new(&m.path).starts_with(top))
        .filter(|m| !(m.local && Some(drives::key(m)) == same))
        .map(|m| m.path.as_str())
        .collect();
    all.sort_unstable();
    all.dedup();
    // /proc covers /proc/sys/...
    let mut short: Vec<&str> = Vec::new();
    for p in all {
        if !short.iter().any(|s| Path::new(p).starts_with(s)) { short.push(p) }
    }
    short
}

fn fill(run: &str, drive: &Drive, mounts: &[Mount]) -> String {
    let skip = others(drive, mounts);
    let excludes: Vec<_> = skip.iter().map(|p| format!("--exclude {}", quote(&glob(p)))).collect();
    let uris: Vec<_> = skip.iter().map(|p| format!("'file://{}'", uri(p))).collect();
    let uris = if uris.is_empty() { "@as []".into() } else { format!("[{}]", uris.join(", ")) };
    // One pass, so a drive's own name can't be mistaken for a placeholder
    let (mut out, mut rest) = (String::new(), run);
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let value = [("{path}", quote(&drive.path)), ("{pool}", quote(&drive.name)), ("{skip}", excludes.join(" ")), ("{skip_uris}", quote(&uris))]
            .into_iter().find(|(name, _)| rest.starts_with(name));
        match value {
            Some((name, v)) => { out.push_str(&v); rest = &rest[name.len()..]; }
            None => { out.push('{'); rest = &rest[1..]; }
        }
    }
    out + rest
}

/// Makes any text one plain word for `sh`
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn glob(s: &str) -> String {
    s.chars().flat_map(|c| "*?[\\".contains(c).then_some('\\').into_iter().chain([c])).collect()
}

fn uri(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTS: &str = "proc /proc proc rw 0 0\nzroot/ROOT/arch / zfs rw 0 0\nzroot/home /home zfs rw 0 0\n\
        systemd-1 /proc/sys/fs/binfmt_misc autofs rw 0 0\nzdata /data zfs rw 0 0\nzdata/nextcloud /data/nextcloud zfs rw 0 0\n\
        systemd-1 /mnt/musk autofs rw 0 0\n/dev/sda1 /run/media/a/It's\\040[1] exfat rw 0 0";

    fn drive(name: &str, path: &str, zfs: bool) -> Drive {
        Drive { name: name.into(), path: path.into(), zfs, used: 1, free: 1 }
    }

    fn runs(d: &Drive, text: &str, have: impl Fn(&str) -> bool) -> Vec<String> {
        parse(text, d, &mounts::parse(MOUNTS), have).unwrap().into_iter()
            .map(|l| match l { Line::Entry(e) => e.run, Line::Divider => "---".into() }).collect()
    }

    #[test]
    fn scans_stay_on_the_drive() {
        let t = "n | terminal | ncdu {skip} {path}\nb | app | x {skip_uris} && baobab {path}";
        assert_eq!(runs(&drive("zroot", "/", true), t, |_| true), [
            r"ncdu --exclude '/data' --exclude '/mnt/musk' --exclude '/proc' --exclude '/run/media/a/It'\''s \[1]' '/'",
            r"x '['\''file:///data'\'', '\''file:///mnt/musk'\'', '\''file:///proc'\'', '\''file:///run/media/a/It%27s%20%5B1%5D'\'']' && baobab '/'",
        ]);
        assert_eq!(runs(&drive("zdata", "/data", true), t, |_| true), ["ncdu  '/data'", "x '@as []' && baobab '/data'"]);
    }

    #[test]
    fn standard_menu() {
        let zfs = runs(&drive("zdata", "/data", true), DEFAULT, |_| true);
        assert_eq!(zfs.len(), 10);
        // Nothing ZFS on a USB stick, no stray divider, and missing programs are hidden
        let usb = runs(&drive("sda1", "/run/media/a/It's [1]", false), DEFAULT, |p| p != "gdu" && p != "gnome-disks");
        assert_eq!(usb.len(), 2);
        assert!(usb[1].ends_with(r"'/run/media/a/It'\''s [1]'"));
    }

    #[test]
    fn mistakes_are_explained() {
        let d = drive("zdata", "/data", true);
        assert!(parse("# x\nHello", &d, &[], |_| true).unwrap_err().contains("line 2"));
        assert!(parse("a | bogus | b", &d, &[], |_| true).unwrap_err().contains("bogus"));
        assert_eq!(program("sudo zpool scrub {pool} && zpool status"), "zpool");
        assert_eq!(program("gsettings set a b && baobab {path}"), "baobab");
    }
}
