import { MOCK_PACKAGES } from "@/core/mock"
import type { MockModule } from "@/core/mock"
import type { HmaAppConfig, HmaConfig } from "./api"

function appConfig(overrides: Partial<HmaAppConfig> = {}): HmaAppConfig {
  return {
    use_whitelist: false,
    exclude_system_apps: true,
    hide_installation_source: false,
    hide_system_installation_source: false,
    exclude_target_installation_source: false,
    invert_activity_launch_protection: false,
    exclude_vold_isolation: false,
    restricted_zygote_permissions: [],
    apply_templates: [],
    apply_presets: [],
    apply_setting_templates: [],
    apply_settings_presets: [],
    extra_settings: { settingsList: [] },
    extra_app_list: [],
    extra_opposite_app_list: [],
    ...overrides,
  }
}

let enabled = true
let backup: HmaConfig | null = null
let config: HmaConfig = {
  config_version: 95,
  detail_log: false,
  error_only_log: false,
  max_log_size: 512,
  force_mount_data: true,
  disable_activity_launch_protection: false,
  alt_app_data_isolation: false,
  alt_vold_app_data_isolation: false,
  skip_system_app_data_isolation: true,
  default_config: null,
  ignored_packages_for_presets: [],
  templates: {
    "root-apps": {
      is_whitelist: false,
      app_list: ["me.weishu.kernelsu", "org.lsposed.manager"],
    },
  },
  settings_templates: {
    "developer-options": [
      { name: "adb_enabled", value: "0", database: "global" },
      { name: "development_settings_enabled", value: "0", database: "global" },
    ],
  },
  scope: {
    "com.google.android.gms": appConfig({
      apply_templates: ["root-apps"],
      extra_app_list: ["com.example.xposed.hider"],
    }),
    "org.telegram.messenger": appConfig({ use_whitelist: true }),
  },
  disabled_hooks: 0,
}

function mutated(input: unknown, change: (draft: HmaConfig) => void): HmaConfig {
  void input
  backup = structuredClone(config)
  const draft = structuredClone(config) as HmaConfig
  change(draft)
  config = draft
  return config
}

const moduleState = () => ({
  installed: true,
  enabled,
  pending_update: false,
  version: "oss-179",
  version_code: "179",
})

const mock: MockModule = {
  feature: { id: "hma-oss", contract: 1 },
  handlers: {
    "hma-oss.status": () => ({
      module: moduleState(),
      bundled_version: "oss-179",
      data_dir: "/data/misc/hide_my_applist_mock",
      config_present: true,
      config_error: null,
      config_version: 95,
      expected_config_version: 95,
      work_mode: enabled ? "ok" : "unknown",
      manager_installed: true,
      scoped_apps: Object.keys(config.scope).length,
      templates: Object.keys(config.templates).length,
      settings_templates: Object.keys(config.settings_templates).length,
      backup_present: backup !== null,
    }),
    "hma-oss.apps": () => ({
      apps: MOCK_PACKAGES.map((entry) => ({
        package_name: entry.packageName,
        system: entry.system,
      })),
    }),
    "hma-oss.config": () => config,
    "hma-oss.scope.set": (_args, _flags, input) => {
      const { package: pkg, patch } = input as {
        package: string
        patch: Partial<HmaAppConfig>
      }
      return mutated(input, (draft) => {
        draft.scope[pkg] = { ...appConfig(), ...draft.scope[pkg], ...patch }
      })
    },
    "hma-oss.scope.remove": (args) =>
      mutated(null, (draft) => {
        delete draft.scope[args[0] ?? ""]
      }),
    "hma-oss.template.set": (_args, _flags, input) => {
      const { name, is_whitelist, app_list } = input as {
        name: string
        is_whitelist: boolean
        app_list: string[]
      }
      return mutated(input, (draft) => {
        draft.templates[name] = { is_whitelist, app_list }
      })
    },
    "hma-oss.template.delete": (args) =>
      mutated(null, (draft) => {
        const name = args[0] ?? ""
        delete draft.templates[name]
        for (const app of Object.values(draft.scope)) {
          app.apply_templates = app.apply_templates.filter((entry) => entry !== name)
        }
      }),
    "hma-oss.settings": (_args, _flags, input) =>
      mutated(input, (draft) => {
        Object.assign(draft, input as Partial<HmaConfig>)
      }),
    "hma-oss.module.set-enabled": (args) => {
      enabled = args[0] !== "false"
      return { module: moduleState(), reboot_required: true }
    },
    "hma-oss.logs": () => ({
      lines: [
        "HMA service initialized in mode 1",
        "Data dir: /data/misc/hide_my_applist_mock",
        "Config synced",
      ],
      total_lines: 3,
    }),
    "hma-oss.restore-backup": () => {
      if (backup) config = backup
      return config
    },
  },
}
export default mock
