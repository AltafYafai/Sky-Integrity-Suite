import { z } from "zod"

import { skyd } from "@/core/skyd"

const bundledModuleSchema = z.object({
  id: z.string(),
  installed: z.boolean(),
  enabled: z.boolean(),
  remove_pending: z.boolean(),
  update_pending: z.boolean(),
  version: z.string().nullable(),
  version_code: z.number().int().nullable(),
  bundled_version: z.string().nullable(),
  bundle_present: z.boolean(),
})
export type BundledModule = z.infer<typeof bundledModuleSchema>

const bundledStatusSchema = z.object({
  modules: z.array(bundledModuleSchema),
  manager: z
    .object({
      kind: z.string(),
      version: z.string().nullable(),
    })
    .nullable(),
  zygisk_next_active: z.boolean(),
  zygisk_modules: z.array(z.string()),
})
export type BundledStatus = z.infer<typeof bundledStatusSchema>

const system = (...args: string[]) => ["system", ...args]

export const zygiskApi = {
  bundled: () => skyd(system("bundled"), { schema: bundledStatusSchema }),
  setEnabled: (id: string, enabled: boolean) =>
    skyd(system("bundled-set-enabled", id, String(enabled)), {
      schema: bundledStatusSchema,
    }),
  install: (id: string) =>
    skyd(system("bundled-install", id), {
      schema: bundledStatusSchema.extend({ reboot_required: z.boolean() }),
    }),
}
