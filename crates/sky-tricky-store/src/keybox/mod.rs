//! Keybox installation for whichever backend is active.
//!
//! Every source (local file, bundled AOSP, generated, URL, custom provider, keybox repo)
//! funnels through [`install`], which cleans, validates, enforces the backend's own keybox
//! rules, backs up the previous file and writes the new one atomically.

use std::fs;

use anyhow::Result;
use serde::Serialize;
use sky_core::{
    Context, Sysroot,
    fs::{backup_copy, modified_unix, write_bytes_preserving},
};

use crate::{
    error::TrickyError,
    model::{Backend, KeyboxStatus, TargetEntry, TargetMode},
    service::active_adapter,
};

/// Play services and the Play Store must be targets for a keybox to
/// sign their attestations; fetching a keybox without them is the
/// most common reason integrity still fails afterwards.
const CORE_TARGETS: [&str; 2] = ["com.google.android.gms", "com.android.vending"];

pub mod decode;
pub mod generate;
pub mod validate;

use validate::KeyboxSummary;

/// AOSP's software attestation keys and certificates, byte-identical to
/// `system/keymaster/contexts/soft_attestation_cert.cpp` (the "AOSP keybox").
pub const AOSP_KEYBOX: &str = include_str!("../../assets/aosp-keybox.xml");

#[derive(Debug, Clone, Serialize)]
pub struct KeyboxInstallData {
    pub backend: Backend,
    pub target_path: String,
    pub backup_path: Option<String>,
    pub size: u64,
    pub source: String,
    pub summary: KeyboxSummary,
}

pub fn status(sysroot: &Sysroot, device_path: &str) -> KeyboxStatus {
    let host_path = sysroot.path(device_path);
    let metadata = fs::metadata(&host_path).ok();
    let exists = metadata.as_ref().is_some_and(fs::Metadata::is_file);
    // Classify the installed keybox for the certification display;
    // an unreadable or malformed file reports unknown/invalid.
    let (level, root_kind, valid) = match fs::read_to_string(&host_path) {
        Ok(text) => match validate::validate(&text) {
            Ok(summary) => (summary.level, summary.root_kind, true),
            Err(_) => ("unknown".to_string(), "unknown".to_string(), false),
        },
        Err(_) => ("unknown".to_string(), "unknown".to_string(), false),
    };
    KeyboxStatus {
        path: device_path.to_owned(),
        exists,
        size: metadata.as_ref().map_or(0, fs::Metadata::len),
        modified_unix: metadata.as_ref().map_or(0, modified_unix),
        level,
        root_kind,
        valid,
    }
}

pub fn install(ctx: &Context, content: &str, source: &str) -> Result<KeyboxInstallData> {
    let (detection, adapter) = active_adapter(&ctx.sysroot)?;
    let cleaned = validate::clean(content)?;
    let summary = validate::validate(&cleaned)?;
    check_backend_rules(detection.backend, &summary)?;

    let device_path = adapter.keybox_path(&ctx.sysroot);
    let host_path = ctx.sysroot.path(&device_path);
    let existed = host_path.is_file();
    let backup = backup_copy(&host_path)?;
    write_bytes_preserving(&host_path, cleaned.as_bytes())?;
    if !existed {
        set_mode(&host_path, 0o644);
    }
    ensure_core_targets(adapter.as_ref(), &ctx.sysroot);
    if detection.backend == Backend::TeeSimulator {
        ensure_generation_mode(&ctx.sysroot, &summary);
    }

    Ok(KeyboxInstallData {
        backend: detection.backend,
        target_path: device_path,
        backup_path: backup.map(|path| ctx.sysroot.display_path(&path)),
        size: cleaned.len() as u64,
        source: source.to_owned(),
        summary,
    })
}

/// Best-effort: make sure Play services and the Play Store are in the
/// backend's target list so the new keybox actually signs their
/// attestations. Failures never fail the keybox installation itself.
fn ensure_core_targets(adapter: &dyn crate::adapters::ConfigAdapter, sysroot: &Sysroot) {
    let Ok(mut config) = adapter.read(sysroot) else {
        return;
    };
    let mut changed = false;
    for package in CORE_TARGETS {
        if !config
            .targets
            .iter()
            .any(|target| target.package_name == package)
        {
            config.targets.push(TargetEntry {
                package_name: package.to_string(),
                mode: TargetMode::Auto,
            });
            changed = true;
        }
    }
    if changed {
        let _ = adapter.write(sysroot, &config);
    }
}

/// TEESimulator patch mode re-signs the real device attestation, so
/// on an unlocked bootloader STRONG can never pass there no matter
/// which keybox is installed. When a hardware-root TEE/StrongBox
/// keybox lands, switch the profiles serving Play services/Store to
/// generation mode, which mints the attestation from the keybox.
/// Direct JSON edit: everything else in config.json is preserved.
fn ensure_generation_mode(sysroot: &Sysroot, summary: &KeyboxSummary) {
    if summary.root_kind != "hardware" || !matches!(summary.level.as_str(), "tee" | "strongbox") {
        return;
    }
    let path = sysroot.path("/data/adb/teesim/config.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return;
    };
    let Ok(mut root) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    if !generation_profiles(&mut root) {
        return;
    }
    let Ok(body) = serde_json::to_string_pretty(&root) else {
        return;
    };
    let _ = write_bytes_preserving(&path, body.as_bytes());
}

/// Sets `mode: generation` on every profile serving the core Play
/// apps. Returns whether anything changed.
fn generation_profiles(root: &mut serde_json::Value) -> bool {
    let Some(profiles) = root
        .get_mut("profiles")
        .and_then(serde_json::Value::as_object_mut)
    else {
        return false;
    };
    let mut changed = false;
    for profile in profiles.values_mut() {
        let Some(profile) = profile.as_object_mut() else {
            continue;
        };
        let serves_core = profile
            .get("apps")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|apps| {
                apps.iter()
                    .any(|app| app.as_str().is_some_and(|pkg| CORE_TARGETS.contains(&pkg)))
            });
        if serves_core && profile.get("mode") != Some(&serde_json::json!("generation")) {
            profile.insert("mode".to_string(), serde_json::json!("generation"));
            changed = true;
        }
    }
    changed
}

/// What each daemon's own keybox loader accepts, so an unusable file never replaces a
/// working one:
/// - OhMyKeymint (`src/keybox.rs`, `KeyBox::from_xml_str`, b12557c) needs an EC key and
///   accepts an optional RSA key. Every supplied key needs a non-empty chain whose
///   `NumberOfCertificates` is right; absent RSA uses its bundled AOSP entry.
/// - TEESimulator (`rust/teesim-km/src/attest.rs`, `parse_algo`) takes either key or both,
///   but every key needs a chain of at least two certificates.
/// - Tricky Store takes any keybox with a certified key.
fn check_backend_rules(backend: Backend, summary: &KeyboxSummary) -> Result<()> {
    let rule = |reason: &str| Err(TrickyError::BackendRule(reason.into()).into());
    match backend {
        Backend::OhMyKeymint if !summary.has_ecdsa => {
            rule("OhMyKeymint requires a keybox with an ECDSA key")
        }
        Backend::OhMyKeymint if summary.chain_lengths.contains(&0) => {
            rule("OhMyKeymint requires a certificate chain for every key")
        }
        Backend::OhMyKeymint if !summary.counts_declared_correctly => {
            rule("OhMyKeymint requires NumberOfCertificates to match each chain")
        }
        Backend::TeeSimulator if summary.chain_lengths.iter().any(|len| *len < 2) => {
            rule("TEESimulator requires certificate chains with at least two certificates")
        }
        _ => Ok(()),
    }
}

/// Keyboxes are a few KiB; anything larger is not a keybox.
const MAX_KEYBOX_BYTES: usize = 1024 * 1024;

pub async fn fetch(url: &str, decode_steps: &str) -> Result<String> {
    decode::check(decode_steps)?;
    if !sky_platform::net::is_web_url(url) {
        return Err(TrickyError::Download(format!("not an http(s) URL: `{url}`")).into());
    }
    let body = sky_platform::net::fetch_bytes(url, MAX_KEYBOX_BYTES)
        .await
        .map_err(|error| TrickyError::Download(format!("{error:#}")))?;

    let decoded = decode::apply(decode_steps, &body)?;
    String::from_utf8(decoded).map_err(|_| {
        TrickyError::InvalidKeybox("downloaded keybox is not UTF-8 text".into()).into()
    })
}

#[cfg(unix)]
fn set_mode(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

#[cfg(not(unix))]
fn set_mode(_path: &std::path::Path, _mode: u32) {}

#[cfg(test)]
mod tests {
    use super::{AOSP_KEYBOX, check_backend_rules, validate};
    use crate::model::Backend;

    #[test]
    fn generation_profiles_only_touch_core_profiles() {
        let mut root = serde_json::json!({
            "version": 1,
            "profiles": {
                "default": { "mode": "patch", "apps": ["com.google.android.gms"], "keep": 1 },
                "bank": { "mode": "generation", "apps": ["com.example.bank"] },
                "other": { "apps": ["com.android.vending"] }
            }
        });
        assert!(super::generation_profiles(&mut root));
        let profiles = root["profiles"].as_object().unwrap();
        assert_eq!(profiles["default"]["mode"], "generation");
        assert_eq!(profiles["default"]["keep"], 1);
        assert_eq!(profiles["bank"]["mode"], "generation");
        assert_eq!(profiles["other"]["mode"], "generation");
        // Idempotent: a second pass changes nothing.
        assert!(!super::generation_profiles(&mut root));
    }

    #[test]
    fn aosp_keybox_is_accepted_by_every_backend() {
        let summary = validate::validate(AOSP_KEYBOX).unwrap();
        for backend in [
            Backend::TrickyStore,
            Backend::TrickyStoreLegacy,
            Backend::TeeSimulator,
            Backend::OhMyKeymint,
        ] {
            check_backend_rules(backend, &summary).unwrap();
        }
    }

    fn summary(
        has_ecdsa: bool,
        has_rsa: bool,
        chain_lengths: Vec<usize>,
    ) -> validate::KeyboxSummary {
        validate::KeyboxSummary {
            keyboxes: 1,
            has_ecdsa,
            has_rsa,
            chain_lengths,
            counts_declared_correctly: true,
            level: "unknown".to_string(),
            root_kind: "unknown".to_string(),
        }
    }

    #[test]
    fn rkp_ecdsa_only_keybox_suits_every_backend() {
        let ec_only = summary(true, false, vec![3]);
        check_backend_rules(Backend::TrickyStore, &ec_only).unwrap();
        check_backend_rules(Backend::TeeSimulator, &ec_only).unwrap();
        check_backend_rules(Backend::TrickyStoreLegacy, &ec_only).unwrap();
        check_backend_rules(Backend::OhMyKeymint, &ec_only).unwrap();
    }

    #[test]
    fn oh_my_keymint_still_requires_a_certified_ec_key() {
        let rsa_only = summary(false, true, vec![3]);
        assert!(check_backend_rules(Backend::OhMyKeymint, &rsa_only).is_err());
        let uncertified_ec = summary(true, false, vec![0]);
        assert!(check_backend_rules(Backend::OhMyKeymint, &uncertified_ec).is_err());
    }

    #[test]
    fn tricky_addon_unknown_keybox_only_suits_tricky_store() {
        // One self-signed EC certificate and an RSA key without a chain.
        let upstream = summary(true, true, vec![1, 0]);
        check_backend_rules(Backend::TrickyStore, &upstream).unwrap();
        assert!(check_backend_rules(Backend::TeeSimulator, &upstream).is_err());
        assert!(check_backend_rules(Backend::OhMyKeymint, &upstream).is_err());
    }

    #[test]
    fn oh_my_keymint_needs_correct_certificate_counts() {
        let mut miscounted = summary(true, false, vec![2]);
        miscounted.counts_declared_correctly = false;
        check_backend_rules(Backend::TeeSimulator, &miscounted).unwrap();
        assert!(check_backend_rules(Backend::OhMyKeymint, &miscounted).is_err());
    }
}
