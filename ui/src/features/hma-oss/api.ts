import { z } from "zod"

import { skyd } from "@/core/skyd"

const hma = (...args: string[]) => ["hma-oss", ...args]

const moduleStateSchema = z.object({
  installed: z.boolean(),
  enabled: z.boolean(),
  pending_update: z.boolean(),
  version: z.string().nullable(),
  version_code: z.string().nullable(),
})
export type HmaModule = z.infer<typeof moduleStateSchema>

const statusSchema = z.object({
  module: moduleStateSchema,
  bundled_version: z.string().nullable(),
  data_dir: z.string().nullable(),
  config_present: z.boolean(),
  config_error: z.string().nullable(),
  config_version: z.number().int().nullable(),
  expected_config_version: z.number().int(),
  work_mode: z.enum(["ok", "no_hooks", "loading", "crashed", "unknown"]),
  manager_installed: z.boolean(),
  scoped_apps: z.number(),
  templates: z.number(),
  settings_templates: z.number(),
  backup_present: z.boolean(),
  filter_total: z.number(),
  system_app_data_isolation: z.boolean().nullable(),
  system_vold_data_isolation: z.boolean().nullable(),
})
export type HmaStatus = z.infer<typeof statusSchema>

const appsSchema = z.object({
  apps: z.array(z.object({ package_name: z.string(), system: z.boolean() })),
})
export type HmaApp = z.infer<typeof appsSchema>["apps"][number]

const templateSchema = z.object({
  is_whitelist: z.boolean(),
  app_list: z.array(z.string()),
})
export type HmaTemplate = z.infer<typeof templateSchema>

const replacementSchema = z.object({
  name: z.string(),
  value: z.string().nullable(),
  database: z.string(),
  connect_to_hook: z.boolean(),
})
export type HmaReplacement = z.infer<typeof replacementSchema>

const appConfigSchema = z.object({
  use_whitelist: z.boolean(),
  exclude_system_apps: z.boolean(),
  hide_installation_source: z.boolean(),
  hide_system_installation_source: z.boolean(),
  exclude_target_installation_source: z.boolean(),
  invert_activity_launch_protection: z.boolean(),
  exclude_vold_isolation: z.boolean(),
  restricted_zygote_permissions: z.array(z.string()),
  apply_templates: z.array(z.string()),
  apply_presets: z.array(z.string()),
  apply_setting_templates: z.array(z.string()),
  apply_settings_presets: z.array(z.string()),
  extra_settings: z.array(replacementSchema),
  extra_app_list: z.array(z.string()),
  extra_opposite_app_list: z.array(z.string()),
})
export type HmaAppConfig = z.infer<typeof appConfigSchema>

const hookItemSchema = z.object({
  class_name: z.string(),
  method_name: z.string(),
  argument_count: z.number().int(),
})
export type HmaHookItem = z.infer<typeof hookItemSchema>

const configSchema = z.object({
  config_version: z.number().int().nullable(),
  detail_log: z.boolean(),
  error_only_log: z.boolean(),
  max_log_size: z.number(),
  force_mount_data: z.boolean(),
  disable_activity_launch_protection: z.boolean(),
  alt_app_data_isolation: z.boolean(),
  alt_vold_app_data_isolation: z.boolean(),
  skip_system_app_data_isolation: z.boolean(),
  default_config: appConfigSchema.nullable(),
  ignored_packages_for_presets: z.array(z.string()),
  templates: z.record(z.string(), templateSchema),
  settings_templates: z.record(z.string(), z.array(replacementSchema)),
  scope: z.record(z.string(), appConfigSchema),
  disabled_hooks: z.array(hookItemSchema),
})
export type HmaConfig = z.infer<typeof configSchema>

/** Partial per-app edit; only present fields are written by the backend. */
export interface HmaAppPatch {
  use_whitelist?: boolean
  exclude_system_apps?: boolean
  hide_installation_source?: boolean
  hide_system_installation_source?: boolean
  exclude_target_installation_source?: boolean
  invert_activity_launch_protection?: boolean
  exclude_vold_isolation?: boolean
  restricted_zygote_permissions?: string[]
  apply_templates?: string[]
  apply_presets?: string[]
  apply_setting_templates?: string[]
  apply_settings_presets?: string[]
  extra_settings?: HmaReplacement[]
  extra_app_list?: string[]
  extra_opposite_app_list?: string[]
}

/** A full app config from the editor, sent as a patch with every field set. */
export function appConfigPatch(config: HmaAppConfig): HmaAppPatch {
  return { ...config }
}

export const DEFAULT_APP_CONFIG: HmaAppConfig = {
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
}

export interface HmaSettingsPatch {
  detail_log?: boolean
  error_only_log?: boolean
  max_log_size?: number
  force_mount_data?: boolean
  disable_activity_launch_protection?: boolean
  alt_app_data_isolation?: boolean
  alt_vold_app_data_isolation?: boolean
  skip_system_app_data_isolation?: boolean
  default_config?: HmaAppPatch | null
  disabled_hooks?: HmaHookItem[]
  ignored_packages_for_presets?: string[]
}

const presetsSchema = z.object({
  app_presets: z.array(z.object({ name: z.string(), packages: z.array(z.string()) })),
  settings_presets: z.array(z.object({ name: z.string(), items: z.array(replacementSchema) })),
})
export type HmaPresets = z.infer<typeof presetsSchema>

const hooksSchema = z.object({
  hooks: z.array(hookItemSchema.extend({ disabled: z.boolean() })),
})

const statsSchema = z.object({
  entries: z.array(
    z.object({
      package_name: z.string(),
      total: z.number(),
      package_manager: z.number(),
      activity_launch: z.number(),
      installer: z.number(),
      settings: z.number(),
      others: z.number(),
    }),
  ),
  total: z.number(),
})
export type HmaStats = z.infer<typeof statsSchema>

const logsSchema = z.object({
  entries: z.array(
    z.object({
      level: z.string(),
      date: z.string(),
      tag: z.string(),
      message: z.string(),
    }),
  ),
  total_entries: z.number(),
})
export type HmaLogs = z.infer<typeof logsSchema>

export interface HmaBackupOptions {
  include_settings: boolean
  trim: boolean
  apps?: string[]
  templates?: string[]
  settings_templates?: string[]
}

export interface HmaImportOptions extends HmaBackupOptions {
  overwrite_apps: boolean
  overwrite_templates: boolean
  overwrite_settings_templates: boolean
}

export const hmaOssApi = {
  status: () => skyd(hma("status"), { schema: statusSchema }),
  apps: () => skyd(hma("apps"), { schema: appsSchema }),
  config: () => skyd(hma("config"), { schema: configSchema }),
  scopeSet: (packageName: string, patch: HmaAppPatch) =>
    skyd(hma("scope", "set"), { input: { package: packageName, patch }, schema: configSchema }),
  scopeRemove: (packageName: string) =>
    skyd(hma("scope", "remove", packageName), { schema: configSchema }),
  scopeBulkSet: (packages: string[], config: HmaAppPatch | null) =>
    skyd(hma("scope", "bulk-set"), {
      input: { packages, config },
      schema: configSchema,
    }),
  templateSet: (name: string, template: HmaTemplate) =>
    skyd(hma("template", "set"), { input: { name, ...template }, schema: configSchema }),
  templateSave: (request: {
    old_name: string | null
    name: string
    is_whitelist: boolean
    app_list: string[]
    applied_packages: string[]
  }) => skyd(hma("template", "save"), { input: request, schema: configSchema }),
  templateDelete: (name: string) => skyd(hma("template", "delete", name), { schema: configSchema }),
  settingsTemplateSave: (request: {
    old_name: string | null
    name: string
    items: HmaReplacement[]
    applied_packages: string[]
  }) => skyd(hma("settings-template", "save"), { input: request, schema: configSchema }),
  settingsTemplateDelete: (name: string) =>
    skyd(hma("settings-template", "delete", name), { schema: configSchema }),
  settings: (patch: HmaSettingsPatch) =>
    skyd(hma("settings"), { input: patch, schema: configSchema }),
  setModuleEnabled: (enabled: boolean) =>
    skyd(hma("module", "set-enabled", String(enabled)), {
      schema: z.object({
        module: moduleStateSchema,
        reboot_required: z.boolean(),
      }),
    }),
  logs: (lines = 300, level = 0, reverse = true) =>
    skyd(
      hma("logs", "--lines", String(lines), "--level", String(level), "--reverse", String(reverse)),
      {
        schema: logsSchema,
      },
    ),
  logsClear: () => skyd(hma("logs-clear"), { schema: z.object({ cleared: z.boolean() }) }),
  restoreBackup: () => skyd(hma("restore-backup"), { schema: configSchema }),
  presets: () => skyd(hma("presets"), { schema: presetsSchema }),
  hooks: () => skyd(hma("hooks"), { schema: hooksSchema }),
  prune: () =>
    skyd(hma("prune"), {
      schema: z.object({
        config: configSchema,
        removed_scope: z.number(),
        removed_entries: z.number(),
      }),
    }),
  resetConfig: () => skyd(hma("reset-config"), { schema: configSchema }),
  cleanEnv: () =>
    skyd(hma("clean-env"), { schema: z.object({ removed_dirs: z.array(z.string()) }) }),
  backupExport: (options: HmaBackupOptions) =>
    skyd(hma("backup-export"), {
      input: options,
      schema: z.object({ content: z.string() }),
    }),
  configImport: (content: string, options: HmaImportOptions) =>
    skyd(hma("config-import"), {
      input: { content, ...options },
      schema: configSchema,
    }),
  stats: () => skyd(hma("stats"), { schema: statsSchema }),
  statsClear: () => skyd(hma("stats-clear"), { schema: statsSchema }),
  diagnose: () =>
    skyd(hma("diagnose"), {
      schema: z.object({
        conflicts: z.array(z.string()),
        work_mode: z.string(),
        config_version: z.number().int().nullable(),
        expected_config_version: z.number().int(),
        data_dir: z.string().nullable(),
      }),
    }),
  migrateConflict: (packageName: string) =>
    skyd(hma("migrate-conflict", packageName), { schema: configSchema }),
  uninstallConflict: (packageName: string) =>
    skyd(hma("uninstall-conflict", packageName), {
      schema: z.object({ uninstalled: z.boolean() }),
    }),
  appUsers: (packageName: string) =>
    skyd(hma("app-users", packageName), {
      schema: z.object({ users: z.array(z.number()) }),
    }),
  appLaunch: (request: { package: string; force_stop: boolean; user: number }) =>
    skyd(hma("app-launch"), {
      input: request,
      schema: z.object({ launched: z.boolean() }),
    }),
  settingsKeys: (database: string) =>
    skyd(hma("settings-keys", database), {
      schema: z.object({ keys: z.array(z.string()) }),
    }),
  inputMethods: () =>
    skyd(hma("input-methods"), {
      schema: z.object({ methods: z.array(z.string()) }),
    }),
}
