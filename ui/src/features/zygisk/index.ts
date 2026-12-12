import { Boxes } from "@lucide/vue"

import { defineFeature } from "@/core/features"
import { localeFiles } from "@/core/i18n"

export default defineFeature({
  id: "zygisk",
  namespace: "zygisk",
  // UI-only page over the `system` backend feature's bundled commands.
  backend: "system",
  contract: 1,
  icon: Boxes,
  order: 70,
  placement: "system",
  routes: [{ path: "", name: "zygisk", component: () => import("./pages/ZygiskPage.vue") }],
  messages: localeFiles(import.meta.glob("./locales/*.json")),
})
