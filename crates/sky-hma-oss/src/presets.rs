//! HMA-OSS preset catalogs and membership detection, ported from the
//! pinned upstream Kotlin detectors (`common/.../app_presets` and
//! `settings_presets`): static exact-match lists, package-name rules,
//! and APK entry/manifest checks.

use std::{collections::BTreeSet, fs::File};

use sky_platform::packages::{self, PackageFilter};
use zip::ZipArchive;

use crate::model::{AppPresetView, PresetsData, ReplacementView, SettingsPresetView};

pub const APP_PRESET_NAMES: [&str; 7] = [
    "accessibility_apps",
    "custom_rom",
    "detector_apps",
    "root_apps",
    "shizuku_dhizuku",
    "sus_apps",
    "xposed",
];
pub const SETTINGS_PRESET_NAMES: [&str; 3] = ["accessibility", "dev_options", "input_method"];

const DETECTOR: &str = "detector_apps";

const SHOULD_NOT_HIDE: &[&str] = &[
    "android",
    "android.media",
    "android.uid.system",
    "android.uid.shell",
    "android.uid.systemui",
    "com.android.permissioncontroller",
    "com.android.providers.downloads",
    "com.android.providers.downloads.ui",
    "com.android.providers.media",
    "com.android.providers.media.module",
    "com.android.providers.settings",
    "com.google.android.providers.media.module",
    "com.google.android.permissioncontroller",
    "com.miui.securitycenter",
];

const DETECTOR_EXACT: &[&str] = &[
    "com.reveny.nativecheck",
    "icu.nullptr.nativetest",
    "io.github.rabehx.securify",
    "com.zhenxi.hunter",
    "io.github.vvb2060.mahoshojo",
    "io.github.huskydg.memorydetector",
    "org.akanework.checker",
    "icu.nullptr.applistdetector",
    "com.byxiaorun.detector",
    "com.kimchangyoun.rootbeerFresh.sample",
    "com.androidfung.drminfo",
    "com.kikyps.crackme",
    "org.matrix.demo",
    "com.rem01gaming.disclosure",
    "luna.safe.luna",
    "com.AndroLua",
    "com.detect.mt",
    "io.liankong.riskdetector",
    "com.suisho.rc",
    "com.ahmed.security_tester",
    "id.my.pjm.qbcd_okr_dvii",
    "wu.Zygisk.Detector",
    "com.atominvention.rootchecker",
    "com.joeykrim.rootcheck",
    "com.longz.detector",
    "com.anycheck.app",
    "by.sheerboy.femboydetector",
    "com.juanma0511.rootdetector",
    "com.lingqing.detector",
    "com.android.nativetest",
    "com.youhu.laifu",
    "wu.Rookie.Detector",
    "com.fkjc.zcro",
    "wu.keyChain.test",
    "at.persie0.root_detection_app",
    "at.austriao.fake_gps_detector_app",
    "io.ngankbakaa.lineage.detector",
    "com.dexprotector.detector.envchecks",
    "krypton.tbsafetychecker",
    "gr.nikolasspyr.integritycheck",
    "com.henrikherzig.playintegritychecker",
    "com.thend.integritychecker",
    "com.flinkapps.safteynet",
    "com.bryancandi.knoxcheck",
];

const ROOT_EXACT: &[&str] = &[
    "io.github.a13e300.ksuwebui",
    "com.fox2code.mmm",
    "id.kuato.diskhealth",
    "com.sunilpaulmathew.debloater",
    "com.garyodernichts.downgrader",
    "eu.roggstar.getmitokens",
    "io.github.domi04151309.powerapp",
    "eu.roggstar.luigithehunter.batterycalibrate",
    "at.or.at.plugoffairplane",
    "tk.giesecke.phoenix",
    "com.corphish.nightlight.generic",
    "com.zinaro.cachecleanerwidget",
    "de.buttercookie.simbadroid",
    "simple.reboot.com",
    "ru.evgeniy.dpitunnel",
    "ca.mudar.fairphone.peaceofmind",
    "com.gitlab.giwiniswut.rwremount",
    "com.machiav3lli.backup",
    "com.bartixxx.opflashcontrol",
    "org.nuntius35.wrongpinshutdown",
    "ru.nsu.bobrofon.easysshfs",
    "x1125io.initdlight",
    "com.byyoung.setting",
    "web1n.stopapp",
    "org.adaway",
    "com.mrsep.ttlchanger",
    "mattecarra.accapp",
    "io.github.saeeddev94.pixelnr",
    "com.js.nowakelock",
    "me.twrp.twrpapp",
    "com.slash.batterychargelimit",
    "com.valhalla.thor",
    "me.itejo443.bindhosts",
    "com.softwarebakery.drivedroid",
    "com.tester.wpswpatester",
    "com.paget96.lsandroid",
    "ua.polodarb.gmsflags",
    "ua.polodarb.gmsflags.reborn",
    "com.tortel.syslog",
    "com.jhc.detach",
    "com.rk.taskmanager",
    "be.mygod.vpnhotspot",
    "com.emanuelef.remote_capture",
    "com.mayank.rucky",
    "org.csploit.android",
    "whid.usb.injector",
    "de.tu_darmstadt.seemoo.nexmon",
    "remote.hid.keyboard.client",
    "de.srlabs.snoopsnitch",
    "com.hijacker",
    "su.sniff.cepter",
    "me.jsonet.jshook",
    "com.simo.fhook",
    "com.omarea.vtools",
    "james.dsp",
    "flar2.exkernelmanager",
    "com.franco.kernel",
    "com.lybxlpsv.kernelmanager",
    "com.html6405.boefflakernelconfig",
    "ccc71.st.cpu",
    "com.umang96.radon",
    "com.rve.rvkernelmanager",
    "id.xms.xtrakernelmanager",
];

const SUSPICIOUS_EXACT: &[&str] = &[
    "com.reveny.vbmetafix.service",
    "berserker.android.apps.sshdroid",
    "com.iamaner.oneclickfreeze",
    "com.shamanland.privatescreenshots",
    "org.connectbot",
    "com.devolutions.remotedesktopmanager",
    "com.anydesk.anydeskandroid",
    "com.carriez.flutter_hbb",
    "com.happymod.apk",
    "com.pd.pdhelper",
    "cm.aptoide.pt",
    "com.speedsoftware.rootexplorer",
    "me.zhanghai.android.files",
    "com.lonelycatgames.Xplore",
    "org.fossify.filemanager",
    "com.amaze.filemanager",
    "com.ceco.gravitybox.unlocker",
];

const ROOT_LIBS: &[&str] = &[
    "libkernelsu.so",
    "libapd.so",
    "libmagisk.so",
    "libmagiskboot.so",
    "libmmrl-file-manager.so",
    "libmmrl-kernelsu.so",
    "libzakoboot.so",
];
const ROOT_ASSETS: &[&str] = &["gamma_profiles.json", "main.jar"];
const SUSPICIOUS_ASSETS: &[&str] = &["APKEditor.pk8", "testkey.pk8", "key/testkey.pk8"];
const ROOT_MANIFEST_WHITELIST: &[&str] = &[
    "org.mozilla.gecko",
    "MEIZUPUSH",
    "hk.alipay.wallet",
    "com.tencent.mm",
    "com.heytap.",
];

fn exact_packages(preset: &str) -> &'static [&'static str] {
    match preset {
        "detector_apps" => DETECTOR_EXACT,
        "root_apps" => ROOT_EXACT,
        "sus_apps" => SUSPICIOUS_EXACT,
        "custom_rom" => &["io.chaldeaprjkt.gamespace", "powersaver.pro"],
        "shizuku_dhizuku" => &["com.rosan.dhizuku"],
        "xposed" => &["org.frknkrc44.hma_oss"],
        _ => &[],
    }
}

fn any_starts(name: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| name.starts_with(prefix))
}

/// String-only detector rules (package name and APK source path).
fn name_rules(preset: &str, name: &str, source_dir: &str) -> bool {
    match preset {
        "detector_apps" => {
            name.starts_with("me.garfieldhan.")
                || name.contains("chunqiu")
                || name.contains("chuqniu")
                || name.ends_with(".duckdetector")
                || name.ends_with(".keyattestation")
        }
        "root_apps" => {
            name.starts_with("dev.ukanth.ufirewall")
                || name.ends_with(".viper4android")
                || name.ends_with(".viperfx")
                || any_starts(name, &["xzr.", "moe.xzr."])
                || name.starts_with("org.lsposed")
                || name.contains(".busybox")
                || name.starts_with("com.drdisagree.iconify")
                || name.starts_with("com.dergoogler.mmrl")
                || name.ends_with(".magisk")
                || name.contains(".apatch.")
                || name.ends_with(".apatch")
                || name.starts_with("com.xayah.databackup")
                || name.starts_with("com.smartpack.")
                || name.starts_with("org.fdroid.fdroid.privileged")
        }
        "custom_rom" => {
            source_dir.contains("_lineage")
                || source_dir.contains("lineage_")
                || any_starts(name, &["lineageos.", "org.lineageos."])
                || name.starts_with("com.caf.")
                || name.starts_with("org.calyxos.")
                || name.starts_with("co.aospa.")
                || name.starts_with("org.omnirom.")
                || name.starts_with("org.protonaosp.")
                || any_starts(name, &["org.evolution.", "org.evolutionx."])
                || name.ends_with(".evolution")
                || name.ends_with(".evolutionx")
                || any_starts(
                    name,
                    &[
                        "com.android.system.switch.",
                        "com.accents.",
                        "com.alpha.",
                        "com.android.systemui.",
                        "com.android.theme.",
                        "com.bootleggers.",
                        "com.custom.overlay.",
                        "com.gnonymous.gvisualmod.",
                        "com.libremobileos.",
                        "com.nikgapps.",
                        "com.potato.",
                    ],
                )
                || name.ends_with(".overlay.fog")
                || name.starts_with("eu.xiaomi.")
        }
        "sus_apps" => any_starts(
            name,
            &[
                "com.offsec.",
                "com.termux",
                "com.realvnc.",
                "nextapp.fx",
                "com.ghisler.",
                "ru.zdevs.",
                "com.mixplorer",
                "bin.mt.",
                "com.x0.strai.",
                "com.microsoft.rdc.",
                "com.teamviewer.",
            ],
        ),
        "shizuku_dhizuku" => name.starts_with("moe.shizuku."),
        _ => false,
    }
}

/// Binary-XML string-pool search: ASCII needles interleaved with NULs,
/// mirroring the upstream manifest scan.
fn manifest_contains(manifest: &[u8], needle: &str) -> bool {
    if needle.is_empty() || needle.len() * 2 > manifest.len() {
        return false;
    }
    let pattern: Vec<u8> = needle.bytes().flat_map(|b| [b, 0]).collect();
    manifest
        .windows(pattern.len())
        .any(|window| window == pattern.as_slice())
}

fn has_entry(zip: &mut ZipArchive<File>, name: &str) -> bool {
    zip.by_name(name).is_ok()
}

fn apk_rules(preset: &str, zip: &mut ZipArchive<File>, manifest: &[u8]) -> bool {
    match preset {
        "accessibility_apps" => {
            manifest_contains(manifest, "android.permission.BIND_ACCESSIBILITY_SERVICE")
        }
        "root_apps" => {
            let libs = ["arm64-v8a", "armeabi-v7a", "x86", "x86_64", "riscv64"]
                .iter()
                .any(|arch| {
                    ROOT_LIBS
                        .iter()
                        .any(|lib| has_entry(zip, &format!("lib/{arch}/{lib}")))
                });
            let assets = ROOT_ASSETS
                .iter()
                .any(|asset| has_entry(zip, &format!("assets/{asset}")));
            if libs || assets {
                return true;
            }
            if ROOT_MANIFEST_WHITELIST
                .iter()
                .any(|needle| manifest_contains(manifest, needle))
            {
                return false;
            }
            manifest_contains(manifest, "android.permission.ACCESS_SUPERUSER")
        }
        "shizuku_dhizuku" => {
            manifest_contains(manifest, "com.rosan.dhizuku.server.provider")
                || manifest_contains(manifest, "rikka.shizuku.ShizukuProvider")
        }
        "sus_apps" => SUSPICIOUS_ASSETS
            .iter()
            .any(|asset| has_entry(zip, &format!("assets/{asset}"))),
        "xposed" => {
            has_entry(zip, "assets/xposed_init") || has_entry(zip, "META-INF/xposed/module.prop")
        }
        _ => false,
    }
}

struct PackageInfo {
    name: String,
    source_dir: String,
    system: bool,
}

fn installed_packages() -> Vec<PackageInfo> {
    let mut packages = Vec::new();
    let mut seen = BTreeSet::new();
    for (filter, system) in [(PackageFilter::User, false), (PackageFilter::System, true)] {
        if let Ok(list) = packages::list_with_paths(filter) {
            for (name, source_dir) in list {
                if seen.insert(name.clone()) {
                    packages.push(PackageInfo {
                        name,
                        source_dir,
                        system,
                    });
                }
            }
        }
    }
    packages
}

/// Computes preset membership for every installed package, minus the
/// packages the user configured to ignore for presets.
#[allow(clippy::too_many_lines)]
pub fn compute(ignored: &BTreeSet<String>) -> PresetsData {
    let mut members: Vec<BTreeSet<String>> =
        APP_PRESET_NAMES.iter().map(|_| BTreeSet::new()).collect();
    for package in installed_packages() {
        if SHOULD_NOT_HIDE.contains(&package.name.as_str()) {
            continue;
        }
        let detector_member = exact_packages(DETECTOR).contains(&package.name.as_str())
            || name_rules(DETECTOR, &package.name, &package.source_dir);
        // Open the APK once for all manifest/entry-based detectors.
        let mut apk: Option<(ZipArchive<File>, Vec<u8>)> = None;
        let mut apk_opened = false;
        for (index, preset) in APP_PRESET_NAMES.iter().enumerate() {
            if (*preset == "accessibility_apps" && package.system)
                || detector_member && matches!(*preset, "accessibility_apps" | "root_apps")
            {
                continue;
            }
            let member = exact_packages(preset).contains(&package.name.as_str())
                || name_rules(preset, &package.name, &package.source_dir)
                || {
                    if !apk_opened {
                        apk_opened = true;
                        if let Ok(file) = File::open(&package.source_dir)
                            && let Ok(mut zip) = ZipArchive::new(file)
                        {
                            use std::io::Read;
                            let manifest = zip
                                .by_name("AndroidManifest.xml")
                                .map(|mut entry| {
                                    let mut buf = Vec::new();
                                    let _ = entry.read_to_end(&mut buf);
                                    buf
                                })
                                .unwrap_or_default();
                            apk = Some((zip, manifest));
                        }
                    }
                    apk.as_mut()
                        .is_some_and(|(zip, manifest)| apk_rules(preset, zip, manifest))
                };
            if member {
                members[index].insert(package.name.clone());
            }
        }
    }
    PresetsData {
        app_presets: APP_PRESET_NAMES
            .iter()
            .zip(members)
            .map(|(name, packages)| AppPresetView {
                name: (*name).to_string(),
                packages: packages
                    .into_iter()
                    .filter(|package| !ignored.contains(package))
                    .collect(),
            })
            .collect(),
        settings_presets: settings_presets(),
    }
}

fn item(name: &str, value: Option<&str>, database: &str) -> ReplacementView {
    ReplacementView {
        name: name.to_string(),
        value: value.map(ToString::to_string),
        database: database.to_string(),
        connect_to_hook: false,
    }
}

/// The three upstream settings presets, verbatim.
pub fn settings_presets() -> Vec<SettingsPresetView> {
    vec![
        SettingsPresetView {
            name: "dev_options".into(),
            items: vec![
                item("adb_enabled", Some("0"), "global"),
                item("adb_wifi_enabled", Some("0"), "global"),
                item("development_settings_enabled", Some("0"), "global"),
                item("hidden_api_policy", None, "global"),
                item("mock_location", Some("0"), "secure"),
                item("adb_allowed_connection_time", None, "global"),
                item("verifier_verify_adb_installs", None, "global"),
            ],
        },
        SettingsPresetView {
            name: "accessibility".into(),
            items: vec![
                item("accessibility_enabled", Some("0"), "secure"),
                item("enabled_accessibility_services", None, "secure"),
            ],
        },
        SettingsPresetView {
            name: "input_method".into(),
            items: vec![
                item(
                    "default_input_method",
                    Some(
                        "com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME",
                    ),
                    "secure",
                ),
                item(
                    "tts_default_synth",
                    Some("com.google.android.tts"),
                    "secure",
                ),
                ReplacementView {
                    connect_to_hook: true,
                    ..item("enabled_input_methods", None, "secure")
                },
            ],
        },
    ]
}
