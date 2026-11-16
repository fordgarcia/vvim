// SPDX-License-Identifier: GPL-3.0-or-later
//! Which Neovim VVIM runs: the system's `nvim` when it is new enough, else one VVIM
//! downloads from Neovim's releases into its data folder (no root, any distribution).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The release VVIM downloads; the digests are GitHub's for its Linux tarballs.
pub const VERSION: &str = "0.12.6";
const DIGESTS: &[(&str, &str)] = &[
    ("x86_64", "474430d53e6264f6d6dd18db42d6dc9df3a1b56ca9e88a325bbf860e1a811d87"),
    ("arm64", "8f1f64a0bdb97247034038c3823c6cbad5bdf9ecd5751b85494b71c3ee04c815"),
];

/// The oldest Neovim VVIM runs on.
pub const MINIMUM: (u32, u32) = (0, 10);

/// `(major, minor)` from `nvim --version`'s first line (`NVIM v0.10.4`).
pub fn parse_version(output: &str) -> Option<(u32, u32)> {
    let v = output.lines().next()?.trim().strip_prefix("NVIM v")?;
    let mut parts = v.split(['.', '-']);
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// The system `nvim` on PATH and its version (`None` for the version: it didn't answer).
pub fn system() -> Option<(PathBuf, Option<(u32, u32)>)> {
    let path = crate::python::which("nvim")?;
    let out = Command::new(&path).arg("--version").output().ok();
    Some((path, out.and_then(|o| parse_version(&String::from_utf8_lossy(&o.stdout)))))
}

/// Where the downloaded Neovim lives under VVIM's data folder (`~/.local/share/vvim`).
pub fn downloaded(data: &Path) -> PathBuf {
    data.join("nvim/bin/nvim")
}

/// The Neovim to run for setting `neovim.source` (auto / system / vvim), or `None`:
/// VVIM asks to download one.
pub fn choose(source: &str, system: Option<&(PathBuf, Option<(u32, u32)>)>, downloaded: Option<&Path>) -> Option<PathBuf> {
    let system = system.filter(|(_, v)| v.is_some_and(|v| v >= MINIMUM)).map(|(p, _)| p.clone());
    let downloaded = downloaded.map(Path::to_path_buf);
    match source {
        "system" => system,
        "vvim" => downloaded,
        _ => system.or(downloaded),
    }
}

/// The release's tarball name and digest for this machine.
fn asset() -> Result<(String, &'static str), String> {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "arm64",
        other => return Err(format!("Neovim publishes no Linux build for {other}: install Neovim {}.{} or newer with your package manager", MINIMUM.0, MINIMUM.1)),
    };
    let digest = DIGESTS.iter().find(|(a, _)| *a == arch).map(|(_, d)| *d).expect("a digest per arch");
    Ok((format!("nvim-linux-{arch}"), digest))
}

/// Downloads Neovim `VERSION` into `data/nvim`, checks its SHA-256, and returns the
/// binary. Blocks (run it on a thread); needs curl, sha256sum and tar.
pub fn download(data: &Path) -> Result<PathBuf, String> {
    let (name, digest) = asset()?;
    let url = format!("https://github.com/neovim/neovim/releases/download/v{VERSION}/{name}.tar.gz");
    std::fs::create_dir_all(data).map_err(|e| format!("cannot create {}: {e}", data.display()))?;
    let tarball = data.join(format!("{name}.tar.gz.part"));
    let unpacked = data.join("nvim.new");
    let run = |cmd: &mut Command, what: &str| -> Result<std::process::Output, String> {
        let out = cmd.output().map_err(|e| format!("{what}: {e}"))?;
        if out.status.success() { Ok(out) } else { Err(format!("{what} failed: {}", String::from_utf8_lossy(&out.stderr).trim())) }
    };
    let result = (|| {
        run(Command::new("curl").args(["-fsSL", "--max-time", "300", "-o"]).arg(&tarball).arg(&url), "download (curl)")?;
        let sum = run(Command::new("sha256sum").arg(&tarball), "sha256sum")?;
        if String::from_utf8_lossy(&sum.stdout).split_whitespace().next() != Some(digest) {
            return Err("the download doesn't match Neovim's published checksum; nothing was installed".to_string());
        }
        let _ = std::fs::remove_dir_all(&unpacked);
        std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
        run(Command::new("tar").args(["-xzf"]).arg(&tarball).arg("--strip-components=1").arg("-C").arg(&unpacked), "unpacking (tar)")?;
        // Swapped in whole, so a failed download never leaves a half-installed Neovim.
        let target = data.join("nvim");
        let _ = std::fs::remove_dir_all(&target);
        std::fs::rename(&unpacked, &target).map_err(|e| e.to_string())?;
        Ok(downloaded(data))
    })();
    let _ = std::fs::remove_file(&tarball);
    let _ = std::fs::remove_dir_all(&unpacked);
    result
}

/// The command a user runs to get Neovim themselves, for this system.
pub fn manual_hint() -> String {
    format!(
        "Install Neovim {0}.{1} or newer from https://github.com/neovim/neovim/releases, or with {2} if your distribution's Neovim is {0}.{1} or newer (Ubuntu 24.04's is 0.9).",
        MINIMUM.0,
        MINIMUM.1,
        crate::run::install(&["neovim"])
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions() {
        assert_eq!(parse_version("NVIM v0.12.6\nBuild type: Release"), Some((0, 12)));
        assert_eq!(parse_version("NVIM v0.11.0-dev-1234+g0abc\n"), Some((0, 11)));
        assert_eq!(parse_version("something else"), None);
    }

    #[test]
    fn auto_prefers_a_new_enough_system_neovim() {
        let new = (PathBuf::from("/usr/bin/nvim"), Some((0, 11)));
        let old = (PathBuf::from("/usr/bin/nvim"), Some((0, 9)));
        let mute = (PathBuf::from("/usr/bin/nvim"), None);
        let ours = Path::new("/d/nvim/bin/nvim");
        assert_eq!(choose("auto", Some(&new), Some(ours)).unwrap(), Path::new("/usr/bin/nvim"));
        assert_eq!(choose("auto", Some(&old), Some(ours)).unwrap(), ours);
        assert_eq!(choose("auto", Some(&mute), None), None);
        assert_eq!(choose("auto", Some(&old), None), None, "too old: ask to download");
        assert_eq!(choose("vvim", Some(&new), Some(ours)).unwrap(), ours);
        assert_eq!(choose("vvim", Some(&new), None), None);
        assert_eq!(choose("system", Some(&old), Some(ours)), None);
    }

    /// Downloads the real release (network, ~11 MB): `cargo test -- --ignored downloads`.
    #[test]
    #[ignore]
    fn downloads_checks_and_runs() {
        let dir = std::env::temp_dir().join(format!("vvim-nvim-test-{}", std::process::id()));
        let nvim = download(&dir).unwrap();
        let out = Command::new(&nvim).arg("--version").output().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(parse_version(&String::from_utf8_lossy(&out.stdout)), Some((0, 12)));
    }
}
