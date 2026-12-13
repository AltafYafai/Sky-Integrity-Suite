// @vitest-environment node
import { existsSync } from "node:fs"

import { afterEach, describe, expect, it } from "vitest"

import type { Host } from "@/core/testing/host"
import { CONTRACT, hasSkyd, installHost } from "@/core/testing/host"

import { zygiskApi } from "./api"

let host: Host | undefined
afterEach(() => {
  host?.dispose()
  host = undefined
})

function deviceFiles() {
  return {
    "/data/adb/ksud": "",
    "/data/adb/modules/zygisksu/module.prop":
      "id=zygisksu\nname=Zygisk Next\nversion=1.5.3\nversionCode=880\n",
    "/data/adb/modules/zygisksu/zygisk/arm64-v8a.so": "",
    "/data/adb/modules/hma_oss_zygisk/module.prop":
      "id=hma_oss_zygisk\nversion=oss-179\nversionCode=179\n",
    "/data/adb/modules/hma_oss_zygisk/zygisk/arm64-v8a.so": "",
    "/data/adb/modules/zygisk-detach/module.prop":
      "id=zygisk-detach\nname=zygisk-detach\nversion=v1.24.0\nversionCode=35\n",
    "/data/adb/modules/zygisk-detach/zygisk/arm64-v8a.so": "",
    "/data/adb/modules/some_other/module.prop": "id=some_other\nversion=1.0\nversionCode=1\n",
  }
}

describe.skipIf(!hasSkyd)("Zygisk bundled API against real skyd", CONTRACT, () => {
  it("reports bundled modules, the manager and Zygisk payloads", async () => {
    host = installHost({ files: deviceFiles() })

    const status = await zygiskApi.bundled()
    expect(status.manager?.kind).toBe("kernel-su")
    expect(status.zygisk_next_active).toBe(true)
    expect(status.zygisk_modules).toEqual(["hma_oss_zygisk", "zygisk-detach", "zygisksu"])
    expect(status.modules).toHaveLength(3)
    expect(status.modules[2]).toMatchObject({
      id: "zygisk-detach",
      installed: true,
      enabled: true,
      version: "v1.24.0",
      version_code: 35,
    })
    expect(status.modules[0]).toMatchObject({
      id: "zygisksu",
      installed: true,
      enabled: true,
      version: "1.5.3",
      version_code: 880,
    })
    expect(status.modules[0]?.bundled_version).toBeNull()
    expect(status.modules[0]?.bundle_present).toBe(false)
  })

  it("toggles the disable flag and rejects unknown modules", async () => {
    host = installHost({ files: deviceFiles() })

    const off = await zygiskApi.setEnabled("zygisksu", false)
    expect(off.zygisk_next_active).toBe(false)
    expect(existsSync(host.path("/data/adb/modules/zygisksu/disable"))).toBe(true)

    const on = await zygiskApi.setEnabled("zygisksu", true)
    expect(on.zygisk_next_active).toBe(true)
    expect(existsSync(host.path("/data/adb/modules/zygisksu/disable"))).toBe(false)

    await expect(zygiskApi.setEnabled("not-bundled", true)).rejects.toMatchObject({
      code: "invalid_bundled_module",
    })
  })

  it("refuses to install without the bundled ZIP", async () => {
    host = installHost({ files: deviceFiles() })
    await expect(zygiskApi.install("zygisksu")).rejects.toMatchObject({
      code: "bundle_missing",
    })
  })
})
