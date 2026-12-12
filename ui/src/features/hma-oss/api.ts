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
})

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
  extra_settings: z.unknown(),
  extra_app_list: z.array(z.string()),
  extra_opposite_app_list: z.array(z.string()),
})
export type HmaAppConfig = z.infer<typeof appConfigSchema>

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
  disabled_hooks: z.number(),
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
  apply_templates?: string[]
  extra_app_list?: string[]
  extra_opposite_app_list?: string[]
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
}

export const hmaOssApi = {
  status: () => skyd(hma("status"), { schema: statusSchema }),
  apps: () => skyd(hma("apps"), { schema: appsSchema }),
  config: () => skyd(hma("config"), { schema: configSchema }),
  scopeSet: (packageName: string, patch: HmaAppPatch) =>
    skyd(hma("scope", "set"), { input: { package: packageName, patch }, schema: configSchema }),
  scopeRemove: (packageName: string) =>
    skyd(hma("scope", "remove", packageName), { schema: configSchema }),
  templateSet: (name: string, template: HmaTemplate) =>
    skyd(hma("template", "set"), { input: { name, ...template }, schema: configSchema }),
  templateDelete: (name: string) => skyd(hma("template", "delete", name), { schema: configSchema }),
  settings: (patch: HmaSettingsPatch) =>
    skyd(hma("settings"), { input: patch, schema: configSchema }),
  setModuleEnabled: (enabled: boolean) =>
    skyd(hma("module", "set-enabled", String(enabled)), {
      schema: z.object({
        module: moduleStateSchema,
        reboot_required: z.boolean(),
      }),
    }),
  logs: (lines = 200) =>
    skyd(hma("logs", "--lines", String(lines)), {
      schema: z.object({ lines: z.array(z.string()), total_lines: z.number() }),
    }),
  restoreBackup: () => skyd(hma("restore-backup"), { schema: configSchema }),
}
