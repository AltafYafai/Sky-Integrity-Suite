// @vitest-environment node
import { readFileSync } from "node:fs"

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

function deviceFiles() {
  return {
    "/data/adb/modules/hma_oss_zygisk/module.prop":
      "id=hma_oss_zygisk\nversion=oss-179\nversionCode=179\n",
    [`${DATA_DIR}/config.json`]: JSON.stringify(CONFIG),
    [`${DATA_DIR}/status.json`]: JSON.stringify({ workMode: 1, managerUid: 10234 }),
    [`${DATA_DIR}/log/runtime.log`]: "first\nsecond\nthird\n",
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

    const logs = await hmaOssApi.logs(2)
    expect(logs.lines).toEqual(["second", "third"])
    expect(logs.total_lines).toBe(3)
  })

  it("manages templates and refuses dangling references", async () => {
    host = installHost({ files: deviceFiles(), userPackages: ["com.example.app"] })

    const created = await hmaOssApi.templateSet("detectors", {
      is_whitelist: true,
      app_list: ["com.example.detector"],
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

  it("toggles the module and restores the backup", async () => {
    host = installHost({ files: deviceFiles(), userPackages: ["com.example.app"] })

    const off = await hmaOssApi.setModuleEnabled(false)
    expect(off.module.enabled).toBe(false)
    expect(off.reboot_required).toBe(true)
    const on = await hmaOssApi.setModuleEnabled(true)
    expect(on.module.enabled).toBe(true)

    await hmaOssApi.scopeRemove("com.example.app")
    expect((await hmaOssApi.config()).scope["com.example.app"]).toBeUndefined()
    const restored = await hmaOssApi.restoreBackup()
    expect(restored.scope["com.example.app"]).toBeDefined()
  })
})
