//! Automatic updates.
//!
//! Every release carries `latest.json` (the version and the SHA-256 of each package) and a signature over it, made
//! with a key only the release pipeline holds. Nothing that fails either check is ever run. Requests go straight
//! to GitHub: never through WireCraft's own proxy, and without anything that identifies the user.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use ring::digest;
use serde::Deserialize;

use crate::engine::{R, VERSION};

pub const RELEASES: &str = "https://github.com/GetAppCraft-Inc/wirecraft/releases";
const PUBLIC_KEY: &str = "dZjvmsAjndAYDXRMlHjvc4abwqBOlMpVLWzFvKIKtY0=";
/// Far above any real package: stops a broken download from filling the disk.
const MAX_PACKAGE: u64 = 300 << 20;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Package {
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Manifest {
    version: String,
    packages: HashMap<String, Package>,
}

/// A version newer than this one. Without a package it can't install itself here (a .deb, a build from source…).
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    pub package: Option<Package>,
}

impl Release {
    pub fn page(&self) -> String {
        format!("{RELEASES}/tag/v{}", self.version)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    /// Newer, but to be installed by hand.
    Available(Release),
    Downloading(Release, f32),
    /// Downloaded and verified: installs on restart.
    Ready(Release, PathBuf),
    Failed(String),
}

/// How this copy was installed, as named in the manifest; `None` when it can't replace itself.
fn package_id() -> Option<&'static str> {
    let exe = std::env::current_exe().ok()?;
    if cfg!(debug_assertions) {
        None
    } else if cfg!(windows) {
        // only the setup program leaves its uninstaller next to the program
        exe.with_file_name("uninstall.exe").is_file().then_some("windows-x64-setup")
    } else if cfg!(target_os = "macos") {
        app_bundle(&exe).map(|_| "macos-app")
    } else {
        std::env::var_os("APPIMAGE").map(|_| "linux-x64-appimage")
    }
}

/// `/Applications/WireCraft.app` for the program inside it.
fn app_bundle(exe: &Path) -> Option<PathBuf> {
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Into::into)
}

/// Numeric comparison of `1.10.2`-style versions. Anything else is never newer.
pub fn newer(candidate: &str, than: &str) -> bool {
    let parse = |v: &str| -> Option<[u64; 3]> {
        let mut it = v.split('.').map(|p| p.parse::<u64>().ok());
        let v = [it.next()??, it.next()??, it.next()??];
        it.next().is_none().then_some(v)
    };
    matches!((parse(candidate), parse(than)), (Some(a), Some(b)) if a > b)
}

fn read_manifest(json: &[u8], signature: &str, public_key: &str) -> R<Manifest> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let key = b64.decode(public_key).map_err(|e| e.to_string())?;
    let sig = b64.decode(signature.trim()).map_err(|_| "The update's signature is malformed")?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
        .verify(json, &sig)
        .map_err(|_| "The update's signature doesn't match WireCraft's key")?;
    let m: Manifest = serde_json::from_slice(json).map_err(|e| format!("The update list can't be read: {e}"))?;
    // the name becomes part of a path and an address
    let plain = |f: &str| !f.is_empty() && !f.starts_with('.') && f.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if !m.packages.values().all(|p| plain(&p.file)) {
        return Err("The update list names an invalid file".into());
    }
    Ok(m)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent("WireCraft-updater")
        .build()
        .into()
}

fn get(agent: &ureq::Agent, url: &str) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    agent.get(url).call()
}

fn network(e: impl std::fmt::Display) -> String {
    format!("Couldn't reach GitHub: {e}")
}

/// Blocking: the newest release, if it is newer than this program.
pub fn check() -> R<Option<Release>> {
    let agent = agent();
    let small = |name: &str| -> R<Option<Vec<u8>>> {
        match get(&agent, &format!("{RELEASES}/latest/download/{name}")) {
            Ok(mut r) => r.body_mut().with_config().limit(1 << 20).read_to_vec().map(Some).map_err(network),
            Err(ureq::Error::StatusCode(404)) => Ok(None),
            Err(e) => Err(network(e)),
        }
    };
    // no release yet, or one published without the signing key
    let (Some(json), Some(sig)) = (small("latest.json")?, small("latest.json.sig")?) else { return Ok(None) };
    let mut m = read_manifest(&json, &String::from_utf8_lossy(&sig), PUBLIC_KEY)?;
    Ok(newer(&m.version, VERSION).then(|| Release { package: package_id().and_then(|id| m.packages.remove(id)), version: m.version }))
}

fn downloads() -> PathBuf {
    wirecraft_core::paths::data_dir().join("updates")
}

/// Blocking: forget packages of earlier updates.
pub fn clean_up() {
    let _ = std::fs::remove_dir_all(downloads());
}

/// Blocking: download the package and check it. `progress` gets 0.0 to 1.0.
pub fn download(r: &Release, progress: impl FnMut(f32)) -> R<PathBuf> {
    let p = r.package.as_ref().ok_or("This copy of WireCraft can't update itself")?;
    let dir = downloads();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&p.file);
    let mut resp = get(&agent(), &format!("{RELEASES}/download/v{}/{}", r.version, p.file)).map_err(network)?;
    save_verified(&mut resp.body_mut().as_reader(), &path, p, progress)?;
    Ok(path)
}

fn save_verified(from: &mut impl Read, path: &Path, p: &Package, mut progress: impl FnMut(f32)) -> R<()> {
    if p.size > MAX_PACKAGE {
        return Err("The update is implausibly large".into());
    }
    let result = (|| {
        let mut out = std::fs::File::create(path).map_err(|e| e.to_string())?;
        let mut hash = digest::Context::new(&digest::SHA256);
        let mut buf = vec![0; 64 << 10];
        let mut done = 0u64;
        loop {
            let n = from.read(&mut buf).map_err(network)?;
            if n == 0 {
                break;
            }
            done += n as u64;
            if done > p.size {
                break;
            }
            hash.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(|e| format!("Couldn't save the update: {e}"))?;
            progress(done as f32 / p.size as f32);
        }
        if done != p.size || hex(hash.finish().as_ref()) != p.sha256 {
            return Err("The download is damaged or was changed on the way; it was not installed".to_string());
        }
        out.sync_all().map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// Start the installation. The caller restores the system proxy before and quits right after.
pub fn install(r: &Release, file: &Path) -> R<()> {
    let p = r.package.as_ref().ok_or("This copy of WireCraft can't update itself")?;
    // it has been lying on disk since the download
    let bytes = std::fs::read(file).map_err(|e| format!("The downloaded update is gone: {e}"))?;
    if hex(digest::digest(&digest::SHA256, &bytes).as_ref()) != p.sha256 {
        return Err("The downloaded update was changed; it was not installed".into());
    }
    let run = |c: &mut std::process::Command| c.spawn().map(|_| ()).map_err(|e| format!("Couldn't start the update: {e}"));
    if cfg!(windows) {
        // passive: shows progress, asks nothing, and starts WireCraft again
        return run(std::process::Command::new(file).args(["/P", "/R"]));
    }
    if cfg!(target_os = "macos") {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let bundle = app_bundle(&exe).ok_or("WireCraft isn't running from an application bundle")?;
        return install_bundle(file, &bundle).and_then(|_| run(std::process::Command::new("open").arg("-n").arg(&bundle).args(["--args", crate::RELAUNCHED])));
    }
    let target = PathBuf::from(std::env::var_os("APPIMAGE").ok_or("WireCraft isn't running from an AppImage")?);
    replace_file(&bytes, &target)?;
    run(std::process::Command::new(&target).arg(crate::RELAUNCHED))
}

/// Swap the program in one step, so that a failure leaves the old one working.
fn replace_file(bytes: &[u8], target: &Path) -> R<()> {
    let fail = |e: std::io::Error| format!("Couldn't replace {}: {e}", target.display());
    let new = target.with_extension("update");
    std::fs::write(&new, bytes).map_err(fail)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(fail)?;
    }
    std::fs::rename(&new, target).map_err(fail)
}

/// Unpack next to the old bundle, then swap the two; the old one comes back if that fails.
fn install_bundle(archive: &Path, bundle: &Path) -> R<()> {
    let fail = |e: std::io::Error| format!("Couldn't replace {}: {e}", bundle.display());
    let staging = bundle.with_extension("update");
    let old = bundle.with_extension("old");
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&old);
    std::fs::create_dir(&staging).map_err(fail)?;
    let ok = std::process::Command::new("tar").arg("-xzf").arg(archive).arg("-C").arg(&staging).status().is_ok_and(|s| s.success());
    let unpacked = staging.join("WireCraft.app");
    let result = if !ok || !unpacked.is_dir() {
        Err("The update can't be unpacked".to_string())
    } else {
        std::fs::rename(bundle, &old).and_then(|_| {
            std::fs::rename(&unpacked, bundle).inspect_err(|_| {
                let _ = std::fs::rename(&old, bundle);
            })
        })
        .map_err(fail)
    };
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_dir_all(&old);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair as _};

    fn signed(json: &str) -> (String, String) {
        let b64 = base64::engine::general_purpose::STANDARD;
        let k = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        (b64.encode(k.sign(json.as_bytes())), b64.encode(k.public_key()))
    }

    const JSON: &str = r#"{"version":"0.3.0","packages":{"windows-x64-setup":{"file":"W-setup.exe","size":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}}}"#;

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("0.10.0", "0.9.9") && newer("1.0.0", "0.99.99"));
        for v in ["0.2.0", "0.1.9", "0.3", "0.3.0-rc.1", "0.3.0.1", "junk", ""] {
            assert!(!newer(v, "0.2.0"), "{v}");
        }
    }

    #[test]
    fn only_a_manifest_signed_with_our_key_is_read() {
        let (sig, key) = signed(JSON);
        assert_eq!(read_manifest(JSON.as_bytes(), &format!("{sig}\n"), &key).unwrap().version, "0.3.0");
        assert!(read_manifest(JSON.replace("0.3.0", "9.9.9").as_bytes(), &sig, &key).is_err());
        assert!(read_manifest(JSON.as_bytes(), &sig, PUBLIC_KEY).is_err());
        assert!(read_manifest(JSON.as_bytes(), "", &key).is_err());
        let evil = JSON.replace("W-setup.exe", "../../evil.exe");
        let (sig, key) = signed(&evil);
        assert!(read_manifest(evil.as_bytes(), &sig, &key).is_err());
    }

    #[test]
    fn a_changed_or_cut_download_is_thrown_away() {
        let (sig, key) = signed(JSON);
        let p = read_manifest(JSON.as_bytes(), &sig, &key).unwrap().packages.remove("windows-x64-setup").unwrap();
        let dir = std::env::temp_dir().join(format!("wirecraft-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p");
        let mut last = 0.0;
        save_verified(&mut &b"abc"[..], &path, &p, |f| last = f).unwrap();
        assert!(path.is_file() && last == 1.0);
        for bad in [&b"abd"[..], b"ab", b"abcd", b""] {
            assert!(save_verified(&mut &bad[..], &path, &p, |_| {}).is_err());
            assert!(!path.exists());
        }
        // replacing a program keeps its name and swaps its content
        std::fs::write(&path, "old").unwrap();
        replace_file(b"new", &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
