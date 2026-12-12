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
      path: "settings",
      component: () => import("./pages/SettingsPage.vue"),
      meta: title("nav.settings"),
    },
    {
      path: "logs",
      component: () => import("./pages/LogsPage.vue"),
      meta: title("nav.logs"),
    },
  ],
  messages: localeFiles(import.meta.glob("./locales/*.json")),
})
