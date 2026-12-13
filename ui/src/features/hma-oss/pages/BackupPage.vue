<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { computed, ref } from "vue"

import { Button } from "@/components/ui/button"
import { Field, FieldContent, FieldLabel } from "@/components/ui/field"
import { Switch } from "@/components/ui/switch"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { notifyError, notifySuccess } from "@/core/notify"

import { hmaOssApi } from "../api"
import AppMultiSelect, { type MultiSelectItem } from "../components/AppMultiSelect.vue"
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

const appNames = computed(() => apps.data.value?.apps.map((app) => app.package_name) ?? [])
const labels = useLabels(appNames)

type Category = "apps" | "templates" | "settingsTemplates"
const picking = ref<Category | null>(null)
const pickSource = ref<"backup" | "import">("backup")

// Backup selections (null = everything is pre-checked when the sheet opens).
const backupApps = ref<string[] | null>(null)
const backupTemplates = ref<string[] | null>(null)
const backupSettings = ref<string[] | null>(null)
const backupIncludeSettings = ref(true)
const backupTrim = ref(false)

const imported = ref<{
  content: string
  apps: string[]
  templates: string[]
  settingsTemplates: string[]
} | null>(null)
const importApps = ref<string[]>([])
const importTemplates = ref<string[]>([])
const importSettings = ref<string[]>([])
const importIncludeSettings = ref(true)
const importTrim = ref(false)
const overwriteApps = ref(true)
const overwriteTemplates = ref(true)
const overwriteSettingsTemplates = ref(true)
const confirmRestore = ref(false)
const fileInput = ref<HTMLInputElement | null>(null)

function selectionItems(category: Category, source: "backup" | "import"): MultiSelectItem[] {
  if (source === "backup") {
    if (category === "apps") {
      return (apps.data.value?.apps ?? []).map((app) => ({
        id: app.package_name,
        label: labels.value.get(app.package_name) ?? app.package_name,
        sub: app.package_name,
      }))
    }
    if (category === "templates") {
      return Object.keys(config.data.value?.templates ?? {}).map((name) => ({
        id: name,
        label: name,
      }))
    }
    return Object.keys(config.data.value?.settings_templates ?? {}).map((name) => ({
      id: name,
      label: name,
    }))
  }
  const all =
    category === "apps"
      ? (imported.value?.apps ?? [])
      : category === "templates"
        ? (imported.value?.templates ?? [])
        : (imported.value?.settingsTemplates ?? [])
  return all.map((name) => ({
    id: name,
    label: category === "apps" ? (labels.value.get(name) ?? name) : name,
    sub: category === "apps" ? name : undefined,
  }))
}

const counts = computed(() => ({
  apps: backupApps.value?.length ?? Object.keys(config.data.value?.scope ?? {}).length,
  templates:
    backupTemplates.value?.length ?? Object.keys(config.data.value?.templates ?? {}).length,
  settingsTemplates:
    backupSettings.value?.length ?? Object.keys(config.data.value?.settings_templates ?? {}).length,
}))

const exportMutation = useMutation({
  mutationFn: () =>
    hmaOssApi.backupExport({
      include_settings: backupIncludeSettings.value,
      trim: backupTrim.value,
      apps: backupApps.value ?? undefined,
      templates: backupTemplates.value ?? undefined,
      settings_templates: backupSettings.value ?? undefined,
    }),
  meta: { errorTitle: () => t("backupTitle") },
  onSuccess: ({ content }) => {
    const stamp = new Date().toISOString().replace("T", "_").replace(/\..*$/, "").replace(/:/g, ".")
    const url = URL.createObjectURL(new Blob([content], { type: "application/json" }))
    const anchor = document.createElement("a")
    anchor.href = url
    anchor.download = `HMA-OSS_config_${stamp}.json`
    anchor.click()
    URL.revokeObjectURL(url)
    notifySuccess(t("exported"))
  },
})

const importMutation = useMutation({
  mutationFn: () =>
    hmaOssApi.configImport(imported.value!.content, {
      include_settings: importIncludeSettings.value,
      trim: importTrim.value,
      overwrite_apps: overwriteApps.value,
      overwrite_templates: overwriteTemplates.value,
      overwrite_settings_templates: overwriteSettingsTemplates.value,
      apps: importApps.value,
      templates: importTemplates.value,
      settings_templates: importSettings.value,
    }),
  meta: { errorTitle: () => t("restoreSection") },
  onSuccess: async (next) => {
    client.setQueryData(CONFIG_KEY, next)
    await client.invalidateQueries({ queryKey: STATUS_KEY })
    await client.invalidateQueries({ queryKey: APPS_KEY })
    imported.value = null
    notifySuccess(t("saved"))
  },
})

async function onFile(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  if (!file) return
  try {
    const content = await file.text()
    const parsed = JSON.parse(content) as Record<string, unknown>
    const keysOf = (key: string) =>
      parsed[key] && typeof parsed[key] === "object" ? Object.keys(parsed[key] as object) : []
    imported.value = {
      content,
      apps: keysOf("scope"),
      templates: keysOf("templates"),
      settingsTemplates: keysOf("settingsTemplates"),
    }
    importApps.value = [...imported.value.apps]
    importTemplates.value = [...imported.value.templates]
    importSettings.value = [...imported.value.settingsTemplates]
    importIncludeSettings.value = parsed.configVersion !== -100
  } catch (error) {
    notifyError(error, t("restoreSection"))
  } finally {
    if (fileInput.value) fileInput.value.value = ""
  }
}

const pickChecked = computed<string[]>({
  get() {
    if (pickSource.value === "import") {
      if (picking.value === "apps") return importApps.value
      if (picking.value === "templates") return importTemplates.value
      return importSettings.value
    }
    if (picking.value === "apps") return backupApps.value ?? []
    if (picking.value === "templates") return backupTemplates.value ?? []
    return backupSettings.value ?? []
  },
  set(value) {
    if (pickSource.value === "import") {
      if (picking.value === "apps") importApps.value = value
      else if (picking.value === "templates") importTemplates.value = value
      else importSettings.value = value
      return
    }
    if (picking.value === "apps") backupApps.value = value
    else if (picking.value === "templates") backupTemplates.value = value
    else backupSettings.value = value
  },
})

function pick(category: Category, source: "backup" | "import") {
  pickSource.value = source
  picking.value = category
}
</script>

<template>
  <div class="flex flex-col gap-6">
    <QueryState
      :loading="config.isPending.value || apps.isPending.value"
      :error="config.error.value ?? apps.error.value"
      @retry="config.refetch()"
    >
      <div v-if="config.data.value" class="flex flex-col gap-6">
        <SectionCard :title="t('backupSection')">
          <div class="flex flex-col gap-3">
            <Button variant="outline" class="justify-between" @click="pick('apps', 'backup')">
              <span>{{ t("backupApps") }}</span>
              <span class="text-muted-foreground">
                {{ t("itemsCount", { count: counts.apps }) }}
              </span>
            </Button>
            <Button variant="outline" class="justify-between" @click="pick('templates', 'backup')">
              <span>{{ t("backupTemplates") }}</span>
              <span class="text-muted-foreground">
                {{ t("itemsCount", { count: counts.templates }) }}
              </span>
            </Button>
            <Button
              variant="outline"
              class="justify-between"
              @click="pick('settingsTemplates', 'backup')"
            >
              <span>{{ t("backupSettingsTemplates") }}</span>
              <span class="text-muted-foreground">
                {{ t("itemsCount", { count: counts.settingsTemplates }) }}
              </span>
            </Button>
            <Field orientation="horizontal">
              <FieldContent class="flex-row items-center justify-between">
                <FieldLabel>{{ t("backupSettings") }}</FieldLabel>
                <Switch v-model="backupIncludeSettings" />
              </FieldContent>
            </Field>
            <Field orientation="horizontal">
              <FieldContent class="flex-row items-center justify-between">
                <FieldLabel>{{ t("trimConfig") }}</FieldLabel>
                <Switch v-model="backupTrim" />
              </FieldContent>
            </Field>
            <Button :disabled="exportMutation.isPending.value" @click="exportMutation.mutate()">
              {{ t("exportButton") }}
            </Button>
          </div>
        </SectionCard>

        <SectionCard :title="t('restoreSection')">
          <div class="flex flex-col gap-3">
            <input
              ref="fileInput"
              type="file"
              accept="application/json,.json"
              class="hidden"
              @change="onFile"
            />
            <Button variant="outline" @click="fileInput?.click()">
              {{ t("importButton") }}
            </Button>
            <template v-if="imported">
              <Button variant="outline" class="justify-between" @click="pick('apps', 'import')">
                <span>{{ t("backupApps") }}</span>
                <span class="text-muted-foreground">
                  {{ t("itemsCount", { count: importApps.length }) }}
                </span>
              </Button>
              <Button
                variant="outline"
                class="justify-between"
                @click="pick('templates', 'import')"
              >
                <span>{{ t("backupTemplates") }}</span>
                <span class="text-muted-foreground">
                  {{ t("itemsCount", { count: importTemplates.length }) }}
                </span>
              </Button>
              <Button
                variant="outline"
                class="justify-between"
                @click="pick('settingsTemplates', 'import')"
              >
                <span>{{ t("backupSettingsTemplates") }}</span>
                <span class="text-muted-foreground">
                  {{ t("itemsCount", { count: importSettings.length }) }}
                </span>
              </Button>
              <Field orientation="horizontal">
                <FieldContent class="flex-row items-center justify-between">
                  <FieldLabel>
                    {{ t("restoreSettings") }}
                    <span v-if="!importIncludeSettings" class="text-muted-foreground">
                      ({{ t("append") }})
                    </span>
                  </FieldLabel>
                  <Switch v-model="importIncludeSettings" />
                </FieldContent>
              </Field>
              <Field orientation="horizontal">
                <FieldContent class="flex-row items-center justify-between">
                  <FieldLabel>{{ t("overwriteApps") }}</FieldLabel>
                  <Switch v-model="overwriteApps" />
                </FieldContent>
              </Field>
              <Field orientation="horizontal">
                <FieldContent class="flex-row items-center justify-between">
                  <FieldLabel>{{ t("overwriteTemplates") }}</FieldLabel>
                  <Switch v-model="overwriteTemplates" />
                </FieldContent>
              </Field>
              <Field orientation="horizontal">
                <FieldContent class="flex-row items-center justify-between">
                  <FieldLabel>{{ t("overwriteSettingsTemplates") }}</FieldLabel>
                  <Switch v-model="overwriteSettingsTemplates" />
                </FieldContent>
              </Field>
              <Field orientation="horizontal">
                <FieldContent class="flex-row items-center justify-between">
                  <FieldLabel>{{ t("trimConfig") }}</FieldLabel>
                  <Switch v-model="importTrim" />
                </FieldContent>
              </Field>
              <Button :disabled="importMutation.isPending.value" @click="confirmRestore = true">
                {{ t("restoreSection") }}
              </Button>
            </template>
          </div>
        </SectionCard>
      </div>
    </QueryState>

    <AppMultiSelect
      :open="picking !== null"
      :title="
        picking === 'apps'
          ? t('backupApps')
          : picking === 'templates'
            ? t('backupTemplates')
            : t('backupSettingsTemplates')
      "
      :items="selectionItems(picking ?? 'apps', pickSource)"
      :checked="pickChecked"
      @update:checked="pickChecked = $event"
      @update:open="(value) => (picking = value ? picking : null)"
    />

    <ConfirmDialog
      v-model:open="confirmRestore"
      :title="t('restoreSection')"
      :description="t('restoreConfirm')"
      :confirm-label="t('restoreSection')"
      destructive
      @confirm="importMutation.mutate()"
    />
  </div>
</template>
