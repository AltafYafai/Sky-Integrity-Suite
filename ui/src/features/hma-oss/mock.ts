import { MOCK_PACKAGES } from "@/core/mock"
import type { MockModule } from "@/core/mock"
import type { HmaAppConfig, HmaConfig, HmaHookItem } from "./api"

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
    extra_settings: [],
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
    "visible-only": {
      is_whitelist: true,
      app_list: ["com.google.android.gms"],
    },
  },
  settings_templates: {
    "developer-options": [
      { name: "adb_enabled", value: "0", database: "global", connect_to_hook: false },
      {
        name: "development_settings_enabled",
        value: "0",
        database: "global",
        connect_to_hook: false,
      },
    ],
  },
  scope: {
    "com.google.android.gms": appConfig({
      apply_templates: ["root-apps"],
      extra_app_list: ["com.example.xposed.hider"],
    }),
    "org.telegram.messenger": appConfig({ use_whitelist: true }),
  },
  disabled_hooks: [],
}

function mutated(change: (draft: HmaConfig) => void): HmaConfig {
  backup = structuredClone(config)
  const draft = structuredClone(config) as HmaConfig
  change(draft)
  config = draft
  return config
}

function syncApplied(
  draft: HmaConfig,
  key: "apply_templates" | "apply_setting_templates",
  name: string,
  applied: string[],
) {
  for (const [pkg, app] of Object.entries(draft.scope)) {
    const list = app[key].filter((entry: string) => entry !== name)
    if (applied.includes(pkg)) list.push(name)
    app[key] = list
  }
}

const moduleState = () => ({
  installed: true,
  enabled,
  pending_update: false,
  version: "oss-179",
  version_code: "179",
})

const stats = () => ({
  entries: [
    {
      package_name: "com.google.android.gms",
      total: 42,
      package_manager: 30,
      activity_launch: 5,
      installer: 4,
      settings: 2,
      others: 1,
    },
    {
      package_name: "org.telegram.messenger",
      total: 3,
      package_manager: 3,
      activity_launch: 0,
      installer: 0,
      settings: 0,
      others: 0,
    },
  ],
  total: 45,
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
      filter_total: 45,
      system_app_data_isolation: false,
      system_vold_data_isolation: false,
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
      return mutated((draft) => {
        draft.scope[pkg] = { ...appConfig(), ...draft.scope[pkg], ...patch }
      })
    },
    "hma-oss.scope.remove": (args) =>
      mutated((draft) => {
        delete draft.scope[args[0] ?? ""]
      }),
    "hma-oss.scope.bulk-set": (_args, _flags, input) => {
      const { packages, config: replacement } = input as {
        packages: string[]
        config: Partial<HmaAppConfig> | null
      }
      return mutated((draft) => {
        for (const pkg of packages) {
          if (replacement) draft.scope[pkg] = { ...appConfig(), ...replacement }
          else delete draft.scope[pkg]
        }
      })
    },
    "hma-oss.template.set": (_args, _flags, input) => {
      const { name, is_whitelist, app_list } = input as {
        name: string
        is_whitelist: boolean
        app_list: string[]
      }
      return mutated((draft) => {
        draft.templates[name] = { is_whitelist, app_list }
      })
    },
    "hma-oss.template.save": (_args, _flags, input) => {
      const { old_name, name, is_whitelist, app_list, applied_packages } = input as {
        old_name: string | null
        name: string
        is_whitelist: boolean
        app_list: string[]
        applied_packages: string[]
      }
      return mutated((draft) => {
        if (old_name && old_name !== name) {
          draft.templates[name] = draft.templates[old_name]!
          delete draft.templates[old_name]
          for (const app of Object.values(draft.scope)) {
            app.apply_templates = app.apply_templates.map((e: string) =>
              e === old_name ? name : e,
            )
          }
        }
        draft.templates[name] = { is_whitelist, app_list }
        syncApplied(draft, "apply_templates", name, applied_packages)
      })
    },
    "hma-oss.template.delete": (args) =>
      mutated((draft) => {
        const name = args[0] ?? ""
        delete draft.templates[name]
        for (const app of Object.values(draft.scope)) {
          app.apply_templates = app.apply_templates.filter((e: string) => e !== name)
        }
      }),
    "hma-oss.settings-template.save": (_args, _flags, input) => {
      const { old_name, name, items, applied_packages } = input as {
        old_name: string | null
        name: string
        items: HmaConfig["settings_templates"][string]
        applied_packages: string[]
      }
      return mutated((draft) => {
        if (old_name && old_name !== name) {
          draft.settings_templates[name] = draft.settings_templates[old_name]!
          delete draft.settings_templates[old_name]
          for (const app of Object.values(draft.scope)) {
            app.apply_setting_templates = app.apply_setting_templates.map((e: string) =>
              e === old_name ? name : e,
            )
          }
        }
        draft.settings_templates[name] = items
        syncApplied(draft, "apply_setting_templates", name, applied_packages)
      })
    },
    "hma-oss.settings-template.delete": (args) =>
      mutated((draft) => {
        const name = args[0] ?? ""
        delete draft.settings_templates[name]
        for (const app of Object.values(draft.scope)) {
          app.apply_setting_templates = app.apply_setting_templates.filter(
            (e: string) => e !== name,
          )
        }
      }),
    "hma-oss.settings": (_args, _flags, input) =>
      mutated((draft) => {
        const patch = input as Record<string, unknown>
        for (const [key, value] of Object.entries(patch)) {
          if (key === "default_config") {
            draft.default_config = value === null ? null : { ...appConfig(), ...(value as object) }
          } else if (key in draft) {
            ;(draft as unknown as Record<string, unknown>)[key] = value
          }
        }
      }),
    "hma-oss.module.set-enabled": (args) => {
      enabled = args[0] !== "false"
      return { module: moduleState(), reboot_required: true }
    },
    "hma-oss.logs": (_args, flags) => {
      const level = Number(flags.level ?? 0)
      const all = [
        { level: "DEBUG", date: "01-01 00:00:01", tag: "HMA-Service", message: "debug detail" },
        {
          level: "INFO",
          date: "01-01 00:00:02",
          tag: "HMA-Service",
          message: "HMA service initialized in mode 1",
        },
        { level: "ERROR", date: "01-01 00:00:03", tag: "HMA-Service", message: "something failed" },
      ]
      const rank = (entry: (typeof all)[number]) =>
        entry.level === "DEBUG" ? 0 : entry.level === "INFO" ? 1 : entry.level === "WARN" ? 2 : 3
      let entries = all.filter((entry) => rank(entry) >= level)
      if (String(flags.reverse ?? "true") === "true") entries = [...entries].reverse()
      return { entries, total_entries: entries.length }
    },
    "hma-oss.logs-clear": () => ({ cleared: true }),
    "hma-oss.restore-backup": () => {
      if (backup) config = backup
      return config
    },
    "hma-oss.presets": () => ({
      app_presets: [
        { name: "detector_apps", packages: ["io.github.vvb2060.mahoshojo"] },
        {
          name: "root_apps",
          packages: ["me.weishu.kernelsu", "org.lsposed.manager", "com.fox2code.mmm"],
        },
        { name: "xposed", packages: ["org.lsposed.manager"] },
        { name: "accessibility_apps", packages: [] },
        { name: "custom_rom", packages: [] },
        { name: "shizuku_dhizuku", packages: [] },
        { name: "sus_apps", packages: ["com.termux"] },
      ],
      settings_presets: [
        {
          name: "dev_options",
          items: [{ name: "adb_enabled", value: "0", database: "global", connect_to_hook: false }],
        },
        {
          name: "accessibility",
          items: [
            {
              name: "accessibility_enabled",
              value: "0",
              database: "secure",
              connect_to_hook: false,
            },
          ],
        },
        {
          name: "input_method",
          items: [
            {
              name: "default_input_method",
              value: "com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME",
              database: "secure",
              connect_to_hook: false,
            },
          ],
        },
      ],
    }),
    "hma-oss.hooks": () => ({
      hooks: [
        {
          class_name: "com.android.server.pm.PackageManagerService",
          method_name: "getPackageInfoInternal",
          argument_count: -1,
          disabled: false,
        },
        {
          class_name: "com.android.server.wm.ActivityStarter",
          method_name: "startActivity",
          argument_count: -1,
          disabled: config.disabled_hooks.length > 0,
        },
        ...(config.disabled_hooks as HmaHookItem[]).map((hook) => ({ ...hook, disabled: true })),
      ],
    }),
    "hma-oss.prune": () => ({
      config: mutated(() => {}),
      removed_scope: 0,
      removed_entries: 0,
    }),
    "hma-oss.reset-config": () =>
      mutated((draft) => {
        draft.scope = {}
        draft.templates = {}
        draft.settings_templates = {}
        draft.default_config = null
      }),
    "hma-oss.clean-env": () => ({ removed_dirs: ["/data/misc/hide_my_applist_mock"] }),
    "hma-oss.backup-export": (_args, _flags, input) => {
      void input
      return { content: JSON.stringify(config) }
    },
    "hma-oss.config-import": (_args, _flags, input) => {
      const { content } = input as { content: string }
      try {
        const parsed = JSON.parse(content) as HmaConfig
        return mutated((draft) => {
          draft.scope = { ...draft.scope, ...parsed.scope }
        })
      } catch {
        return config
      }
    },
    "hma-oss.stats": () => stats(),
    "hma-oss.stats-clear": () => ({ entries: [], total: 0 }),
    "hma-oss.diagnose": () => ({
      conflicts: [],
      work_mode: enabled ? "ok" : "unknown",
      config_version: 95,
      expected_config_version: 95,
      data_dir: "/data/misc/hide_my_applist_mock",
    }),
    "hma-oss.migrate-conflict": () => config,
    "hma-oss.uninstall-conflict": () => ({ uninstalled: true }),
    "hma-oss.app-users": () => ({ users: [0] }),
    "hma-oss.app-launch": () => ({ launched: true }),
    "hma-oss.settings-keys": (_args, flags) => ({
      keys:
        String(flags.database ?? "secure") === "global"
          ? ["adb_enabled", "development_settings_enabled"]
          : ["android_id", "default_input_method"],
    }),
    "hma-oss.input-methods": () => ({
      methods: ["com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME"],
    }),
  },
}
export default mock
