//! Status and lifecycle for the third-party modules bundled inside Sky
//! Integrity Suite and installed at boot (`zygisksu`, `hma_oss_zygisk`,
//! `zygisk-detach`):
//! which build is installed, whether it is enabled, and reinstalling the
//! bundled ZIP through the root manager.

use std::{fs, path::PathBuf};

use anyhow::{Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sky_core::{Context, fs as core_fs};
use sky_platform::{
    modules::{self, MODULES_DIR},
    root,
};

use crate::{SystemError, info::RootManagerInfo};

struct BundledDef {
    id: &'static str,
    /// Directory inside our own module that stages the bundle.
    bundle_dir: &'static str,
    zip: &'static str,
    /// Stamp file (under our data root) recording the installed ZIP hash,
    /// shared with `boot-completed.sh`.
    stamp: &'static str,
}

const BUNDLED: &[BundledDef] = &[
    BundledDef {
        id: "zygisksu",
        bundle_dir: "zygisk-next",
        zip: "zygisk-next.zip",
        stamp: "zygisk-next.sha256",
    },
    BundledDef {
        id: "hma_oss_zygisk",
        bundle_dir: "hma-oss",
        zip: "hma-oss-zygisk.zip",
        stamp: "hma-oss.sha256",
    },
    BundledDef {
        id: "zygisk-detach",
        bundle_dir: "zygisk-detach",
        zip: "zygisk-detach.zip",
        stamp: "zygisk-detach.sha256",
    },
];

fn definition(id: &str) -> Result<&'static BundledDef> {
    BUNDLED
        .iter()
        .find(|def| def.id == id)
        .ok_or_else(|| SystemError::InvalidBundledModule(id.to_owned()).into())
}

#[derive(Debug, Clone, Serialize)]
pub struct BundledModule {
    pub id: String,
    pub installed: bool,
    pub enabled: bool,
    pub remove_pending: bool,
    pub update_pending: bool,
    pub version: Option<String>,
    pub version_code: Option<u64>,
    pub bundled_version: Option<String>,
    pub bundle_present: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BundledStatus {
    pub modules: Vec<BundledModule>,
    pub manager: Option<RootManagerInfo>,
    /// ZygiskNext is installed and enabled, so it is the Zygisk provider.
    pub zygisk_next_active: bool,
    /// Installed modules shipping a `zygisk/` payload directory.
    pub zygisk_modules: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BundledInstallData {
    #[serde(flatten)]
    pub status: BundledStatus,
    pub reboot_required: bool,
}

fn bundled_version(ctx: &Context, def: &BundledDef) -> Option<String> {
    let text = core_fs::read_optional(&ctx.paths.root.join(def.bundle_dir).join("build.json"))
        .ok()
        .flatten()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value
        .get("tag")
        .and_then(serde_json::Value::as_str)
        .map(ToString::to_string)
}

fn zip_path(ctx: &Context, def: &BundledDef) -> PathBuf {
    ctx.paths.root.join(def.bundle_dir).join(def.zip)
}

fn module_entry(ctx: &Context, def: &BundledDef) -> BundledModule {
    let info = modules::find(&ctx.sysroot, def.id);
    BundledModule {
        id: def.id.to_string(),
        installed: info.is_some(),
        enabled: info.as_ref().is_some_and(|info| info.is_active()),
        remove_pending: info.as_ref().is_some_and(|info| info.remove_pending),
        update_pending: info.as_ref().is_some_and(|info| info.update_pending),
        version: info.as_ref().and_then(|info| info.version.clone()),
        version_code: info.and_then(|info| info.version_code),
        bundled_version: bundled_version(ctx, def),
        bundle_present: zip_path(ctx, def).is_file(),
    }
}

fn zygisk_modules(ctx: &Context) -> Vec<String> {
    let base = ctx.sysroot.path(MODULES_DIR);
    let Ok(entries) = fs::read_dir(&base) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("zygisk").is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    ids.sort();
    ids
}

pub fn status(ctx: &Context) -> BundledStatus {
    let modules: Vec<BundledModule> = BUNDLED.iter().map(|def| module_entry(ctx, def)).collect();
    let zygisk_next_active = modules
        .iter()
        .find(|module| module.id == "zygisksu")
        .is_some_and(|module| module.enabled);
    BundledStatus {
        manager: root::detect(&ctx.sysroot).map(|manager| RootManagerInfo {
            version: manager.version(),
            kind: manager.kind,
        }),
        modules,
        zygisk_next_active,
        zygisk_modules: zygisk_modules(ctx),
    }
}

pub fn set_enabled(ctx: &Context, id: &str, enabled: bool) -> Result<BundledStatus> {
    let def = definition(id)?;
    let dir = ctx.sysroot.path(MODULES_DIR).join(def.id);
    ensure!(
        dir.is_dir(),
        SystemError::InvalidBundledModule(format!("{id} is not installed"))
    );
    let flag = dir.join("disable");
    if enabled {
        let _ = fs::remove_file(&flag);
    } else {
        core_fs::write_string_atomic(&flag, "")?;
    }
    Ok(status(ctx))
}

fn stamp_path(ctx: &Context, def: &BundledDef) -> PathBuf {
    ctx.sysroot
        .path("/data/adb/sky-integrity-suite")
        .join(def.stamp)
}

fn write_stamp(ctx: &Context, def: &BundledDef, zip: &std::path::Path) -> Result<()> {
    let bytes = fs::read(zip)?;
    let digest = Sha256::digest(&bytes);
    let stamp = stamp_path(ctx, def);
    if let Some(parent) = stamp.parent() {
        fs::create_dir_all(parent)?;
    }
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    core_fs::write_string_atomic(&stamp, &format!("{hex}\n"))
}

pub fn install(ctx: &Context, id: &str) -> Result<BundledInstallData> {
    let def = definition(id)?;
    let zip = zip_path(ctx, def);
    ensure!(
        zip.is_file(),
        SystemError::BundleMissing(zip.display().to_string())
    );
    let manager = root::detect(&ctx.sysroot).ok_or(SystemError::NoRootManager)?;
    manager.install_module(&zip.to_string_lossy())?;
    // Keep the boot-time installer from reinstalling the same ZIP.
    write_stamp(ctx, def, &zip)?;
    Ok(BundledInstallData {
        status: status(ctx),
        reboot_required: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sky_core::{AppPaths, Sysroot};

    struct Fixture {
        _temp: tempfile::TempDir,
        ctx: Context,
        sysroot: PathBuf,
    }

    fn fixture() -> Fixture {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("module");
        let sysroot = temp.path().join("sys");
        for (dir, zip, tag) in [
            ("zygisk-next", "zygisk-next.zip", "v1.5.3"),
            ("hma-oss", "hma-oss-zygisk.zip", "oss-179"),
            ("zygisk-detach", "zygisk-detach.zip", "v1.24.0"),
        ] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join(zip), b"zip-bytes").unwrap();
            fs::write(
                root.join(dir).join("build.json"),
                format!(r#"{{"tag":"{tag}"}}"#),
            )
            .unwrap();
        }
        let module = |id: &str, version: &str, code: &str, zygisk: bool| {
            let dir = sysroot.join("data/adb/modules").join(id);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("module.prop"),
                format!("id={id}\nversion={version}\nversionCode={code}\n"),
            )
            .unwrap();
            if zygisk {
                fs::create_dir_all(dir.join("zygisk")).unwrap();
            }
            dir
        };
        module("zygisksu", "1.5.3", "880", true);
        module("hma_oss_zygisk", "oss-179", "179", true);
        module("zygisk-detach", "v1.24.0", "35", true);
        module("some_other", "1.0", "1", false);
        Fixture {
            ctx: Context {
                paths: AppPaths::for_root(&root, &temp.path().join("data")),
                sysroot: Sysroot::new(&sysroot),
            },
            sysroot,
            _temp: temp,
        }
    }

    #[test]
    fn status_reports_bundled_modules_and_zygisk_payloads() {
        let fixture = fixture();
        let status = status(&fixture.ctx);
        assert!(status.zygisk_next_active);
        assert_eq!(
            status.zygisk_modules,
            ["hma_oss_zygisk", "zygisk-detach", "zygisksu"]
        );
        let detach = &status.modules[2];
        assert_eq!(detach.id, "zygisk-detach");
        assert_eq!(detach.version.as_deref(), Some("v1.24.0"));
        assert_eq!(detach.bundled_version.as_deref(), Some("v1.24.0"));
        assert!(detach.bundle_present && detach.enabled);
        let next = &status.modules[0];
        assert_eq!(next.id, "zygisksu");
        assert_eq!(next.version.as_deref(), Some("1.5.3"));
        assert_eq!(next.bundled_version.as_deref(), Some("v1.5.3"));
        assert!(next.bundle_present && next.enabled);
        assert!(status.manager.is_none());
    }

    #[test]
    fn set_enabled_toggles_disable_flag() {
        let fixture = fixture();
        let status = set_enabled(&fixture.ctx, "zygisksu", false).unwrap();
        assert!(!status.zygisk_next_active);
        let flag = fixture.sysroot.join("data/adb/modules/zygisksu/disable");
        assert!(flag.is_file());
        let status = set_enabled(&fixture.ctx, "zygisksu", true).unwrap();
        assert!(status.zygisk_next_active);
        assert!(!flag.exists());
        assert!(set_enabled(&fixture.ctx, "unknown_module", true).is_err());
    }

    #[test]
    fn install_requires_zip_and_root_manager() {
        let fixture = fixture();
        // ZIP present but no root manager in the fixture sysroot.
        let error = install(&fixture.ctx, "zygisksu").unwrap_err();
        assert!(matches!(
            error.downcast_ref::<SystemError>(),
            Some(SystemError::NoRootManager)
        ));
        // Unknown bundle id.
        assert!(install(&fixture.ctx, "nope").is_err());
        // Stamp writing records the bundled ZIP hash for the boot installer.
        let def = definition("zygisksu").unwrap();
        write_stamp(&fixture.ctx, def, &zip_path(&fixture.ctx, def)).unwrap();
        let stamp = fs::read_to_string(stamp_path(&fixture.ctx, def)).unwrap();
        assert_eq!(stamp.trim().len(), 64);
    }
}
