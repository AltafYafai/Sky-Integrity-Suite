import { EyeOff } from "@lucide/vue"

import { defineFeature } from "@/core/features"
import { localeFiles } from "@/core/i18n"

import { NAMESPACE } from "./i18n"

const title = (key: string) => ({ titleKey: `${NAMESPACE}.${key}` })

export default defineFeature({
  id: "hma-oss",
  namespace: NAMESPACE,
  icon: EyeOff,
  order: 20,
  routes: [
    { path: "", name: "hma-oss", component: () => import("./pages/StatusPage.vue") },
    {
      path: "apps",
      component: () => import("./pages/AppsPage.vue"),
      meta: title("nav.apps"),
    },
    {
      path: "templates",
      component: () => import("./pages/TemplatesPage.vue"),
      meta: title("nav.templates"),
    },
    {
      path: "presets",
      component: () => import("./pages/PresetsPage.vue"),
      meta: title("navPresets"),
    },
    {
      path: "bulk",
      component: () => import("./pages/BulkPage.vue"),
      meta: title("navBulk"),
    },
    {
      path: "settings",
      component: () => import("./pages/SettingsPage.vue"),
      meta: title("nav.settings"),
    },
    {
      path: "logs",
      component: () => import("./pages/LogsPage.vue"),
      meta: title("nav.logs"),
    },
    {
      path: "backup",
      component: () => import("./pages/BackupPage.vue"),
      meta: title("navBackup"),
    },
    {
      path: "fix",
      component: () => import("./pages/FixPage.vue"),
      meta: title("navFix"),
    },
    {
      path: "about",
      component: () => import("./pages/AboutPage.vue"),
      meta: title("navAbout"),
    },
  ],
  messages: localeFiles(import.meta.glob("./locales/*.json")),
})
