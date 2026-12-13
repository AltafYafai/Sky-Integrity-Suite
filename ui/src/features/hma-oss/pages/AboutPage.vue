<script setup lang="ts">
import { Globe, Send, BookOpen } from "@lucide/vue"

import { Button } from "@/components/ui/button"
import KeyValueList from "@/core/components/KeyValueList.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { openExternal } from "@/core/links"

import { useHmaI18n } from "../i18n"
import { useStatusQuery } from "../queries"
import { computed } from "vue"

const { t } = useHmaI18n()
const status = useStatusQuery()
const rows = computed(() => [
  {
    label: t("bundledVersion"),
    value: status.data.value?.bundled_version ?? "—",
  },
  {
    label: t("moduleVersion"),
    value: status.data.value?.module.version ?? "—",
  },
  {
    label: t("configVersion"),
    value: status.data.value?.config_version ?? "—",
  },
])

const links = [
  {
    label: "linkGithub",
    url: "https://github.com/frknkrc44/HMA-OSS",
    icon: Globe,
  },
  { label: "linkTelegram", url: "https://t.me/aerathfuns", icon: Send },
  {
    label: "linkWiki",
    url: "https://github.com/frknkrc44/HMA-OSS/wiki",
    icon: BookOpen,
  },
] as const
</script>

<template>
  <div class="flex flex-col gap-6">
    <SectionCard>
      <div class="flex flex-col gap-4">
        <div>
          <h2 class="text-lg font-semibold">{{ t("meta.title") }}</h2>
          <p class="text-muted-foreground mt-1 text-sm leading-6">
            {{ t("meta.description") }}
          </p>
        </div>
        <KeyValueList :rows="rows" />
        <div class="flex flex-wrap gap-2">
          <Button
            v-for="link in links"
            :key="link.url"
            variant="outline"
            size="sm"
            @click="openExternal(link.url)"
          >
            <component :is="link.icon" />
            {{ t(link.label) }}
          </Button>
        </div>
      </div>
    </SectionCard>

    <SectionCard :title="t('aboutTitle')">
      <p class="text-sm leading-6 whitespace-pre-line">{{ t("aboutDescription") }}</p>
    </SectionCard>

    <SectionCard :title="t('aboutFork')">
      <p class="text-sm leading-6 whitespace-pre-line">{{ t("aboutForkDescription") }}</p>
    </SectionCard>

    <p class="text-muted-foreground text-xs leading-5">{{ t("aboutLicense") }}</p>
  </div>
</template>
