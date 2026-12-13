// @vitest-environment node
import { existsSync, readFileSync } from "node:fs"

import { afterEach, describe, expect, it } from "vitest"

import type { Host } from "@/core/testing/host"
import { CONTRACT, hasSkyd, installHost } from "@/core/testing/host"

import { hmaOssApi } from "./api"

let host: Host | undefined
afterEach(() => {
  host?.dispose()
  host = undefined
})

const DATA_DIR = "/data/misc/hide_my_applist_contract"
const CONFIG = {
  configVersion: 95,
  detailLog: false,
  futureField: "keep-me",
  templates: {
    "root-apps": { isWhitelist: false, appList: ["me.weishu.kernelsu"] },
  },
  scope: {
    "com.example.app": {
      useWhitelist: false,
      excludeSystemApps: true,
      applyTemplates: ["root-apps"],
      applyPresets: ["preset-x"],
      extraAppList: ["com.hidden.one"],
    },
  },
}

const LOG_TEXT =
  [
    "[DEBUG] <01-01 00:00:01> (HMA-Service) debug detail",
    "[ INFO] <01-01 00:00:02> (HMA-Service) service ready",
    "[ERROR] <01-01 00:00:03> (HMA-Service) something failed",
  ].join("\n") + "\n"

function deviceFiles() {
  return {
    "/data/adb/modules/hma_oss_zygisk/module.prop":
      "id=hma_oss_zygisk\nversion=oss-179\nversionCode=179\n",
    [`${DATA_DIR}/config.json`]: JSON.stringify(CONFIG),
    [`${DATA_DIR}/status.json`]: JSON.stringify({ workMode: 1, managerUid: 10234 }),
    [`${DATA_DIR}/log/runtime.log`]: LOG_TEXT,
    [`${DATA_DIR}/filter_count.json`]: JSON.stringify({
      filterCounts: {
        "com.example.app": {
          packageManagerCount: 7,
          activityLaunchCount: 0,
          installerCount: 0,
          settingsCount: 0,
          othersCount: 0,
        },
      },
    }),
  }
}

describe.skipIf(!hasSkyd)("HMA-OSS API against real skyd", CONTRACT, () => {
  it("reports status, config and apps", async () => {
    host = installHost({
      files: deviceFiles(),
      userPackages: ["com.example.app", "org.telegram.messenger"],
      systemPackages: ["com.android.settings"],
    })

    const status = await hmaOssApi.status()
    expect(status.module).toMatchObject({ installed: true, enabled: true, version: "oss-179" })
    expect(status.work_mode).toBe("ok")
    expect(status.config_version).toBe(95)
    expect(status.scoped_apps).toBe(1)
    expect(status.templates).toBe(1)
    expect(status.filter_total).toBe(7)

    const config = await hmaOssApi.config()
    expect(config.scope["com.example.app"]?.apply_presets).toEqual(["preset-x"])
    expect(config.scope["com.example.app"]?.extra_app_list).toEqual(["com.hidden.one"])
    expect(config.templates["root-apps"]?.app_list).toEqual(["me.weishu.kernelsu"])

    const apps = await hmaOssApi.apps()
    expect(apps.apps.map((app) => app.package_name)).toEqual([
      "com.example.app",
      "org.telegram.messenger",
      "com.android.settings",
    ])
    expect(apps.apps[2]?.system).toBe(true)
  })

  it("edits scope and settings without dropping unknown fields", async () => {
    host = installHost({ files: deviceFiles(), userPackages: ["com.example.app"] })

    const next = await hmaOssApi.scopeSet("com.example.app", {
      use_whitelist: true,
      hide_installation_source: true,
    })
    expect(next.scope["com.example.app"]?.use_whitelist).toBe(true)
    expect(next.scope["com.example.app"]?.hide_installation_source).toBe(true)
    expect(next.scope["com.example.app"]?.apply_presets).toEqual(["preset-x"])

    const stored = JSON.parse(readFileSync(host.path(`${DATA_DIR}/config.json`), "utf8")) as Record<
      string,
      unknown
    >
    expect(stored.futureField).toBe("keep-me")
    expect(
      (stored.scope as Record<string, Record<string, unknown>>)["com.example.app"]?.useWhitelist,
    ).toBe(true)

    const settings = await hmaOssApi.settings({ detail_log: true })
    expect(settings.detail_log).toBe(true)
    expect(settings.max_log_size).toBe(512)

    const logs = await hmaOssApi.logs(10, 0, false)
    expect(logs.total_entries).toBe(3)
    expect(logs.entries[1]?.message).toBe("service ready")
    const errors = await hmaOssApi.logs(10, 3, true)
    expect(errors.entries).toHaveLength(1)
    expect(errors.entries[0]?.level).toBe("ERROR")
  })

  it("manages templates and refuses dangling references", async () => {
    host = installHost({ files: deviceFiles(), userPackages: ["com.example.app"] })

    const created = await hmaOssApi.templateSave({
      old_name: null,
      name: "detectors",
      is_whitelist: true,
      app_list: ["com.example.detector"],
      applied_packages: [],
    })
    expect(created.templates.detectors).toEqual({
      is_whitelist: true,
      app_list: ["com.example.detector"],
    })

    await expect(
      hmaOssApi.scopeSet("com.example.app", { apply_templates: ["missing"] }),
    ).rejects.toMatchObject({ code: "invalid_input" })

    const removed = await hmaOssApi.templateDelete("root-apps")
    expect(removed.templates["root-apps"]).toBeUndefined()
    expect(removed.scope["com.example.app"]?.apply_templates).toEqual([])
  })

  it("renames templates and syncs applied apps, manages settings templates", async () => {
    host = installHost({ files: deviceFiles(), userPackages: ["com.example.app"] })

    const renamed = await hmaOssApi.templateSave({
      old_name: "root-apps",
      name: "superuser",
      is_whitelist: false,
      app_list: ["me.weishu.kernelsu", "com.fox2code.mmm"],
      applied_packages: ["com.example.app"],
    })
    expect(renamed.templates["root-apps"]).toBeUndefined()
    expect(renamed.templates.superuser?.app_list).toHaveLength(2)
    expect(renamed.scope["com.example.app"]?.apply_templates).toEqual(["superuser"])

    const withSettings = await hmaOssApi.settingsTemplateSave({
      old_name: null,
      name: "no-dev",
      items: [{ name: "adb_enabled", value: "0", database: "global", connect_to_hook: false }],
      applied_packages: ["com.example.app"],
    })
    expect(withSettings.settings_templates["no-dev"]?.[0]?.name).toBe("adb_enabled")
    expect(withSettings.scope["com.example.app"]?.apply_setting_templates).toEqual(["no-dev"])

    const deleted = await hmaOssApi.settingsTemplateDelete("no-dev")
    expect(deleted.settings_templates["no-dev"]).toBeUndefined()
    expect(deleted.scope["com.example.app"]?.apply_setting_templates).toEqual([])
  })

  it("bulk-applies, prunes, resets and toggles the module", async () => {
    host = installHost({ files: deviceFiles(), userPackages: ["com.example.app"] })

    const bulk = await hmaOssApi.scopeBulkSet(["com.example.a", "com.example.b"], {
      use_whitelist: true,
      extra_app_list: ["com.hidden.one"],
    })
    expect(bulk.scope["com.example.a"]?.use_whitelist).toBe(true)
    expect(bulk.scope["com.example.b"]?.extra_app_list).toEqual(["com.hidden.one"])

    const cleared = await hmaOssApi.scopeBulkSet(["com.example.a"], null)
    expect(cleared.scope["com.example.a"]).toBeUndefined()

    const pruned = await hmaOssApi.prune()
    // com.example.app stays installed; com.example.b does not.
    expect(pruned.config.scope["com.example.app"]).toBeDefined()
    expect(pruned.config.scope["com.example.b"]).toBeUndefined()
    expect(pruned.removed_scope).toBe(1)

    const reset = await hmaOssApi.resetConfig()
    expect(Object.keys(reset.scope)).toEqual([])

    const off = await hmaOssApi.setModuleEnabled(false)
    expect(off.module.enabled).toBe(false)
    expect(off.reboot_required).toBe(true)
    const on = await hmaOssApi.setModuleEnabled(true)
    expect(on.module.enabled).toBe(true)
  })

  it("exports and imports backups, applies default config and hooks", async () => {
    host = installHost({ files: deviceFiles(), userPackages: ["com.example.app"] })

    const exported = await hmaOssApi.backupExport({
      include_settings: false,
      trim: false,
    })
    const parsed = JSON.parse(exported.content) as Record<string, unknown>
    expect(parsed.configVersion).toBe(-100)
    expect(parsed.detailLog).toBeUndefined()
    expect(parsed.scope).toBeTypeOf("object")

    const withDefault = await hmaOssApi.settings({
      default_config: { use_whitelist: true },
      disabled_hooks: [
        {
          class_name: "com.android.server.pm.PackageManagerService",
          method_name: "getPackageInfoInternal",
          argument_count: -1,
        },
      ],
    })
    expect(withDefault.default_config?.use_whitelist).toBe(true)
    expect(withDefault.disabled_hooks).toHaveLength(1)

    const imported = await hmaOssApi.configImport(exported.content, {
      include_settings: false,
      trim: false,
      overwrite_apps: false,
      overwrite_templates: true,
      overwrite_settings_templates: true,
    })
    expect(imported.scope["com.example.app"]).toBeDefined()
    expect(imported.config_version).toBe(95)
    // Settings survive a settings-less append import.
    expect(imported.disabled_hooks).toHaveLength(1)

    await expect(
      hmaOssApi.configImport("{broken", {
        include_settings: true,
        trim: false,
        overwrite_apps: true,
        overwrite_templates: true,
        overwrite_settings_templates: true,
      }),
    ).rejects.toMatchObject({ code: "invalid_input" })

    const hooks = await hmaOssApi.hooks()
    expect(
      hooks.hooks.some(
        (hook) =>
          hook.class_name === "com.android.server.pm.PackageManagerService" && hook.disabled,
      ),
    ).toBe(true)
  })

  it("computes presets, stats and diagnostics", async () => {
    host = installHost({
      files: deviceFiles(),
      userPackages: ["com.example.app", "com.fox2code.mmm", "moe.shizuku.launcher"],
    })

    const presets = await hmaOssApi.presets()
    const rootApps = presets.app_presets.find((preset) => preset.name === "root_apps")
    expect(rootApps?.packages).toContain("com.fox2code.mmm")
    const shizuku = presets.app_presets.find((preset) => preset.name === "shizuku_dhizuku")
    expect(shizuku?.packages).toContain("moe.shizuku.launcher")
    expect(presets.settings_presets.map((preset) => preset.name)).toEqual([
      "dev_options",
      "accessibility",
      "input_method",
    ])

    const stats = await hmaOssApi.stats()
    expect(stats.total).toBe(7)
    expect(stats.entries[0]?.package_manager).toBe(7)
    const cleared = await hmaOssApi.statsClear()
    expect(cleared.total).toBe(0)

    const diagnose = await hmaOssApi.diagnose()
    expect(diagnose.conflicts).toEqual([])
    expect(diagnose.work_mode).toBe("ok")

    const keys = await hmaOssApi.settingsKeys("secure")
    expect(Array.isArray(keys.keys)).toBe(true)
    expect(existsSync(host.path(`${DATA_DIR}/config.json`))).toBe(true)
  })

  it("restores the pre-edit backup", async () => {
    host = installHost({ files: deviceFiles(), userPackages: ["com.example.app"] })

    await hmaOssApi.scopeRemove("com.example.app")
    expect((await hmaOssApi.config()).scope["com.example.app"]).toBeUndefined()
    const restored = await hmaOssApi.restoreBackup()
    expect(restored.scope["com.example.app"]).toBeDefined()
  })
})
