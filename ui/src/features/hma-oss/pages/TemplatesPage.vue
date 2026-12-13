<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { computed, ref } from "vue"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { notifySuccess } from "@/core/notify"

import { hmaOssApi, type HmaConfig, type HmaReplacement, type HmaTemplate } from "../api"
import SettingsTemplateEditor from "../components/SettingsTemplateEditor.vue"
import TemplateEditor from "../components/TemplateEditor.vue"
import { useHmaI18n } from "../i18n"
import {
  APPS_KEY,
  CONFIG_KEY,
  STATUS_KEY,
  useAppsQuery,
  useConfigQuery,
  useLabels,
} from "../queries"

const { t } = useHmaI18n()
const client = useQueryClient()
const config = useConfigQuery()
const apps = useAppsQuery()

const appEditor = ref<{ name: string | null; isWhitelist: boolean } | null>(null)
const settingsEditor = ref<{ name: string | null } | null>(null)

const templates = computed(() =>
  Object.entries(config.data.value?.templates ?? {}).sort(([a], [b]) => a.localeCompare(b)),
)
const settingTemplates = computed(() =>
  Object.entries(config.data.value?.settings_templates ?? {}).sort(([a], [b]) =>
    a.localeCompare(b),
  ),
)
const appNames = computed(() => (apps.data.value?.apps ?? []).map((app) => app.package_name))
const labels = useLabels(appNames)

function appliedOf(
  data: HmaConfig,
  key: "apply_templates" | "apply_setting_templates",
  name: string,
): string[] {
  return Object.entries(data.scope)
    .filter(([, app]) => app[key].includes(name))
    .map(([pkg]) => pkg)
}

function scopedCandidates(whitelist?: boolean) {
  const scope = config.data.value?.scope ?? {}
  return Object.entries(scope)
    .filter(([_, app]) => whitelist === undefined || app.use_whitelist === whitelist)
    .map(([packageName]) => ({
      packageName,
      label: labels.value.get(packageName) ?? packageName,
    }))
}

function applyConfig(next: Awaited<ReturnType<typeof hmaOssApi.config>>) {
  client.setQueryData(CONFIG_KEY, next)
  void client.invalidateQueries({ queryKey: STATUS_KEY })
  void client.invalidateQueries({ queryKey: APPS_KEY })
  void client.invalidateQueries({ queryKey: ["hma-oss", "presets"] })
}

const saveTemplate = useMutation({
  mutationFn: (request: Parameters<typeof hmaOssApi.templateSave>[0]) =>
    hmaOssApi.templateSave(request),
  meta: { errorTitle: () => t("templatesTitle") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})
const deleteTemplate = useMutation({
  mutationFn: (name: string) => hmaOssApi.templateDelete(name),
  meta: { errorTitle: () => t("deleteTemplate") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})
const saveSettingsTemplate = useMutation({
  mutationFn: (request: Parameters<typeof hmaOssApi.settingsTemplateSave>[0]) =>
    hmaOssApi.settingsTemplateSave(request),
  meta: { errorTitle: () => t("templatesTitle") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})
const deleteSettingsTemplate = useMutation({
  mutationFn: (name: string) => hmaOssApi.settingsTemplateDelete(name),
  meta: { errorTitle: () => t("deleteTemplate") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})

const templateInitial = computed<HmaTemplate | null>(() =>
  appEditor.value?.name ? (config.data.value?.templates[appEditor.value.name] ?? null) : null,
)
const settingsInitial = computed<readonly HmaReplacement[] | null>(() =>
  settingsEditor.value?.name
    ? (config.data.value?.settings_templates[settingsEditor.value.name] ?? null)
    : null,
)
</script>

<template>
  <div class="flex flex-col gap-6">
    <p class="text-muted-foreground text-sm leading-6">{{ t("templatesHelp") }}</p>
    <QueryState
      :loading="config.isPending.value || apps.isPending.value"
      :error="config.error.value ?? apps.error.value"
      @retry="config.refetch()"
    >
      <div v-if="config.data.value && apps.data.value" class="flex flex-col gap-6">
        <SectionCard :title="t('templatesTitle')">
          <div class="flex flex-col gap-2">
            <div class="flex flex-wrap gap-2">
              <Button
                variant="outline"
                size="sm"
                @click="appEditor = { name: null, isWhitelist: false }"
              >
                {{ t("createBlacklistTemplate") }}
              </Button>
              <Button
                variant="outline"
                size="sm"
                @click="appEditor = { name: null, isWhitelist: true }"
              >
                {{ t("createWhitelistTemplate") }}
              </Button>
              <Button variant="outline" size="sm" @click="settingsEditor = { name: null }">
                {{ t("createSettingsTemplate") }}
              </Button>
            </div>
            <div class="flex flex-col">
              <button
                v-for="[name, template] in templates"
                :key="name"
                type="button"
                class="state-layer hover:bg-accent flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 text-start"
                @click="appEditor = { name, isWhitelist: template.is_whitelist }"
              >
                <span class="min-w-0 flex-1">
                  <span class="block truncate text-sm font-medium [overflow-wrap:anywhere]">
                    {{ name }}
                  </span>
                  <span class="text-muted-foreground text-xs">
                    {{
                      t("templateApplied", {
                        count: appliedOf(config.data.value, "apply_templates", name).length,
                      })
                    }}
                  </span>
                </span>
                <Badge variant="secondary">
                  {{ template.is_whitelist ? t("whitelist") : t("blacklist") }}
                </Badge>
              </button>
              <p v-if="!templates.length" class="text-muted-foreground px-3 py-2 text-sm">
                {{ t("noTemplates") }}
              </p>
            </div>
          </div>
        </SectionCard>

        <SectionCard :title="t('applySettingTemplates')">
          <div class="flex flex-col">
            <button
              v-for="[name, items] in settingTemplates"
              :key="name"
              type="button"
              class="state-layer hover:bg-accent flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 text-start"
              @click="settingsEditor = { name }"
            >
              <span class="min-w-0 flex-1">
                <span class="block truncate text-sm font-medium [overflow-wrap:anywhere]">
                  {{ name }}
                </span>
                <span class="text-muted-foreground text-xs">
                  {{ t("templateSettingCount", { count: items.length }) }}
                  ·
                  {{
                    t("templateApplied", {
                      count: appliedOf(config.data.value, "apply_setting_templates", name).length,
                    })
                  }}
                </span>
              </span>
            </button>
            <p v-if="!settingTemplates.length" class="text-muted-foreground px-3 py-2 text-sm">
              {{ t("noTemplates") }}
            </p>
          </div>
        </SectionCard>
      </div>
    </QueryState>

    <TemplateEditor
      v-if="appEditor && config.data.value && apps.data.value"
      :open="appEditor !== null"
      :name="appEditor.name"
      :is-whitelist="appEditor.isWhitelist"
      :initial="templateInitial"
      :existing-names="Object.keys(config.data.value.templates)"
      :apps="apps.data.value.apps"
      :labels="labels"
      :scoped-candidates="scopedCandidates(appEditor.isWhitelist)"
      :applied-initial="
        appEditor.name ? appliedOf(config.data.value, 'apply_templates', appEditor.name) : []
      "
      @update:open="(value) => (appEditor = value ? appEditor : null)"
      @save="saveTemplate.mutate($event)"
      @remove="appEditor?.name && deleteTemplate.mutate(appEditor.name)"
    />
    <SettingsTemplateEditor
      v-if="settingsEditor && config.data.value"
      :open="settingsEditor !== null"
      :name="settingsEditor.name"
      :initial="settingsInitial"
      :existing-names="Object.keys(config.data.value.settings_templates)"
      :scoped-candidates="scopedCandidates(false)"
      :applied-initial="
        settingsEditor.name
          ? appliedOf(config.data.value, 'apply_setting_templates', settingsEditor.name)
          : []
      "
      @update:open="(value) => (settingsEditor = value ? settingsEditor : null)"
      @save="saveSettingsTemplate.mutate($event)"
      @remove="settingsEditor?.name && deleteSettingsTemplate.mutate(settingsEditor.name)"
    />
  </div>
</template>
