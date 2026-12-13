import type { MockModule } from "@/core/mock"
import type { BundledModule } from "./api"

let modules: BundledModule[] = [
  {
    id: "zygisksu",
    installed: true,
    enabled: true,
    remove_pending: false,
    update_pending: false,
    version: "1.5.3",
    version_code: 880,
    bundled_version: "v1.5.3",
    bundle_present: true,
  },
  {
    id: "hma_oss_zygisk",
    installed: true,
    enabled: true,
    remove_pending: false,
    update_pending: false,
    version: "oss-179",
    version_code: 179,
    bundled_version: "oss-179",
    bundle_present: true,
  },
  {
    id: "zygisk-detach",
    installed: true,
    enabled: true,
    remove_pending: false,
    update_pending: false,
    version: "v1.24.0",
    version_code: 35,
    bundled_version: "v1.24.0",
    bundle_present: true,
  },
]

function status() {
  return {
    modules,
    manager: { kind: "kernel-su", version: "v3.0.0" },
    zygisk_next_active: modules.find((module) => module.id === "zygisksu")?.enabled ?? false,
    zygisk_modules: ["hma_oss_zygisk", "zygisk-detach", "zygisksu"],
  }
}

const mock: MockModule = {
  // The page is UI for the `system` backend feature, so the mock stands in for it.
  feature: { id: "system", contract: 1 },
  handlers: {
    "system.bundled": () => status(),
    "system.bundled-set-enabled": (args) => {
      const [id, enabled] = args
      modules = modules.map((module) =>
        module.id === id ? { ...module, enabled: enabled !== "false" } : module,
      )
      return status()
    },
    "system.bundled-install": () => ({ ...status(), reboot_required: true }),
    "system.update.check": (_args, flags) => ({
      channel: String(flags.channel ?? "stable"),
      current_version: "1.0.0",
      current_version_code: 200,
      available: false,
      version: "1.0.0",
      version_code: 200,
      changelog: null,
    }),
    "system.update.install": () => ({
      version: "1.0.0",
      version_code: 200,
      output: "ok",
      reboot_required: true,
    }),
  },
}
export default mock
