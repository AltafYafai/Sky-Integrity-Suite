<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { computed, ref } from "vue"

import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer"
import { Field, FieldContent, FieldLabel } from "@/components/ui/field"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { notifySuccess } from "@/core/notify"

import {
  appConfigPatch,
  hmaOssApi,
  type HmaAppConfig,
  type HmaHookItem,
  type HmaSettingsPatch,
} from "../api"
import AppEditor from "../components/AppEditor.vue"
import { useHmaI18n } from "../i18n"
import {
  CONFIG_KEY,
  STATUS_KEY,
  useAppsQuery,
  useConfigQuery,
  useHooksQuery,
  useLabels,
  useStatusQuery,
} from "../queries"

const { t } = useHmaI18n()
const client = useQueryClient()
const config = useConfigQuery()
const status = useStatusQuery()
const apps = useAppsQuery()
const hooks = useHooksQuery()

const appNames = computed(() => apps.data.value?.apps.map((app) => app.package_name) ?? [])
const labels = useLabels(appNames)

const data = computed(() => config.data.value)
const loggingLevel = computed(() => {
  if (!data.value) return 1
  if (data.value.detail_log) return 0
  if (data.value.error_only_log) return 2
  return 1
})

function applyConfig(next: Awaited<ReturnType<typeof hmaOssApi.config>>) {
  client.setQueryData(CONFIG_KEY, next)
  void client.invalidateQueries({ queryKey: STATUS_KEY })
}

const saveSettings = useMutation({
  mutationFn: (patch: HmaSettingsPatch) => hmaOssApi.settings(patch),
  meta: { errorTitle: () => t("settingsTitle") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})

const prune = useMutation({
  mutationFn: () => hmaOssApi.prune(),
  meta: { errorTitle: () => t("clearUninstalled") },
  onSuccess: (result) => {
    applyConfig(result.config)
    notifySuccess(t("pruneDone", { scope: result.removed_scope, entries: result.removed_entries }))
  },
})
const reset = useMutation({
  mutationFn: () => hmaOssApi.resetConfig(),
  meta: { errorTitle: () => t("resetConfig") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})
const cleanEnv = useMutation({
  mutationFn: () => hmaOssApi.cleanEnv(),
  meta: { errorTitle: () => t("forceCleanEnv") },
  onSuccess: async () => {
    notifySuccess(t("saved"), t("rebootRequired"))
    await client.invalidateQueries({ queryKey: STATUS_KEY })
    await client.invalidateQueries({ queryKey: CONFIG_KEY })
  },
})

const confirmPrune = ref(false)
const confirmReset = ref(false)
const confirmClean = ref(false)
const confirmVold = ref(false)
const defaultEditorOpen = ref(false)
const hooksOpen = ref(false)
const hooksDraft = ref<Set<string>>(new Set())

function hookKey(hook: HmaHookItem): string {
  return `${hook.class_name}::${hook.method_name}::${hook.argument_count}`
}

function openHooks() {
  hooksDraft.value = new Set((data.value?.disabled_hooks ?? []).map((hook) => hookKey(hook)))
  hooksOpen.value = true
}

function toggleHook(key: string, checked: boolean | "indeterminate") {
  const next = new Set(hooksDraft.value)
  if (checked === true) next.add(key)
  else next.delete(key)
  hooksDraft.value = next
}

function saveHooks() {
  const selected = (hooks.data.value?.hooks ?? [])
    .filter((hook) => hooksDraft.value.has(hookKey(hook)))
    .map(({ class_name, method_name, argument_count }) => ({
      class_name,
      method_name,
      argument_count,
    }))
  saveSettings.mutate({ disabled_hooks: selected })
  hooksOpen.value = false
}

function saveDefault(result: { enabled: boolean; config: HmaAppConfig }) {
  saveSettings.mutate({
    default_config: result.enabled ? appConfigPatch(result.config) : null,
  })
}

function onVoldToggle(value: boolean) {
  if (value) {
    confirmVold.value = true
  } else {
    saveSettings.mutate({ alt_vold_app_data_isolation: false })
  }
}

const maxLogSizes = [
  { value: "256", label: "256K" },
  { value: "512", label: "512K" },
  { value: "1024", label: "1M" },
  { value: "4096", label: "4M" },
  { value: "8192", label: "8M" },
]
</script>

<template>
  <div class="flex flex-col gap-6">
    <QueryState
      :loading="config.isPending.value || status.isPending.value"
      :error="config.error.value ?? status.error.value"
      @retry="config.refetch()"
    >
      <div v-if="data && status.data.value" class="flex flex-col gap-6">
        <SectionCard :title="t('settingsModule')">
          <div class="flex flex-col gap-4">
            <div class="flex items-center justify-between gap-3">
              <div class="min-w-0">
                <p class="text-sm font-medium">{{ t("defaultConfig") }}</p>
                <p class="text-muted-foreground text-xs">
                  {{ data.default_config ? t("enabled") : t("disabled") }}
                </p>
              </div>
              <Button variant="outline" size="sm" @click="defaultEditorOpen = true">
                {{ t("editSetting") }}
              </Button>
            </div>
            <Field orientation="horizontal">
              <FieldContent class="flex-row items-center justify-between">
                <FieldLabel>{{ t("disableActivityLaunchProtection") }}</FieldLabel>
                <Switch
                  :model-value="data.disable_activity_launch_protection"
                  :disabled="saveSettings.isPending.value"
                  @update:model-value="
                    saveSettings.mutate({ disable_activity_launch_protection: $event })
                  "
                />
              </FieldContent>
            </Field>
            <div class="flex items-center justify-between gap-3">
              <div class="min-w-0">
                <p class="text-sm font-medium">{{ t("disableHooks") }}</p>
                <p class="text-muted-foreground text-xs">{{ t("hooksHint") }}</p>
              </div>
              <Button variant="outline" size="sm" @click="openHooks">
                {{ data.disabled_hooks.length }}
              </Button>
            </div>
          </div>
        </SectionCard>

        <SectionCard :title="t('dataIsolation')">
          <div class="flex flex-col gap-4">
            <Field orientation="horizontal">
              <FieldContent class="flex-row items-center justify-between">
                <div>
                  <FieldLabel>{{ t("altAppDataIsolation") }}</FieldLabel>
                  <p class="text-muted-foreground text-xs">
                    {{
                      t("systemDefault", {
                        state:
                          status.data.value.system_app_data_isolation === null
                            ? "—"
                            : status.data.value.system_app_data_isolation
                              ? t("yes")
                              : t("no"),
                      })
                    }}
                    · {{ t("needReboot") }}
                  </p>
                </div>
                <Switch
                  :model-value="data.alt_app_data_isolation"
                  :disabled="
                    saveSettings.isPending.value ||
                    status.data.value.system_app_data_isolation === true
                  "
                  @update:model-value="saveSettings.mutate({ alt_app_data_isolation: $event })"
                />
              </FieldContent>
            </Field>
            <Field orientation="horizontal">
              <FieldContent class="flex-row items-center justify-between">
                <div>
                  <FieldLabel>{{ t("altVoldAppDataIsolation") }}</FieldLabel>
                  <p class="text-muted-foreground text-xs">
                    {{
                      t("systemDefault", {
                        state:
                          status.data.value.system_vold_data_isolation === null
                            ? "—"
                            : status.data.value.system_vold_data_isolation
                              ? t("yes")
                              : t("no"),
                      })
                    }}
                    · {{ t("needReboot") }}
                  </p>
                </div>
                <Switch
                  :model-value="data.alt_vold_app_data_isolation"
                  :disabled="
                    saveSettings.isPending.value ||
                    status.data.value.system_vold_data_isolation === true
                  "
                  @update:model-value="onVoldToggle($event)"
                />
              </FieldContent>
            </Field>
            <Field v-if="data.alt_vold_app_data_isolation" orientation="horizontal">
              <FieldContent class="flex-row items-center justify-between">
                <FieldLabel>{{ t("skipSystemAppDataIsolation") }}</FieldLabel>
                <Switch
                  :model-value="data.skip_system_app_data_isolation"
                  :disabled="saveSettings.isPending.value"
                  @update:model-value="
                    saveSettings.mutate({ skip_system_app_data_isolation: $event })
                  "
                />
              </FieldContent>
            </Field>
            <Field orientation="horizontal">
              <FieldContent class="flex-row items-center justify-between">
                <FieldLabel>{{ t("forceMountData") }}</FieldLabel>
                <Switch
                  :model-value="data.force_mount_data"
                  :disabled="saveSettings.isPending.value"
                  @update:model-value="saveSettings.mutate({ force_mount_data: $event })"
                />
              </FieldContent>
            </Field>
          </div>
        </SectionCard>

        <SectionCard :title="t('loggingLevel')">
          <div class="flex flex-col gap-4">
            <div class="flex flex-wrap gap-1" role="group" :aria-label="t('loggingLevel')">
              <Button
                size="sm"
                :variant="loggingLevel === 0 ? 'default' : 'outline'"
                @click="saveSettings.mutate({ detail_log: true, error_only_log: false })"
              >
                {{ t("levelDebug") }}
              </Button>
              <Button
                size="sm"
                :variant="loggingLevel === 1 ? 'default' : 'outline'"
                @click="saveSettings.mutate({ detail_log: false, error_only_log: false })"
              >
                {{ t("levelDefault") }}
              </Button>
              <Button
                size="sm"
                :variant="loggingLevel === 2 ? 'default' : 'outline'"
                @click="saveSettings.mutate({ detail_log: false, error_only_log: true })"
              >
                {{ t("levelError") }}
              </Button>
            </div>
            <div class="flex flex-col gap-2">
              <Label>{{ t("maxLogSize") }}</Label>
              <Select
                :model-value="String(data.max_log_size)"
                @update:model-value="saveSettings.mutate({ max_log_size: Number($event) })"
              >
                <SelectTrigger class="max-w-40">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem
                    v-for="option in maxLogSizes"
                    :key="option.value"
                    :value="option.value"
                  >
                    {{ option.label }}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>
        </SectionCard>

        <SectionCard :title="t('serviceActions')">
          <div class="flex flex-wrap gap-2">
            <Button variant="outline" @click="confirmPrune = true">
              {{ t("clearUninstalled") }}
            </Button>
            <Button variant="outline" @click="confirmReset = true">
              {{ t("resetConfig") }}
            </Button>
            <Button variant="destructive" @click="confirmClean = true">
              {{ t("forceCleanEnv") }}
            </Button>
          </div>
        </SectionCard>
      </div>
    </QueryState>

    <AppEditor
      v-if="defaultEditorOpen && data && apps.data.value"
      v-model:open="defaultEditorOpen"
      package-name="default"
      :label="t('defaultConfig')"
      mode="default"
      :config="data"
      :initial="data.default_config"
      :initial-enabled="data.default_config !== null"
      :apps="apps.data.value.apps"
      :labels="labels"
      :global-alt-vold="data.alt_vold_app_data_isolation"
      :global-disable-activity-launch-protection="data.disable_activity_launch_protection"
      @save="saveDefault"
    />

    <Drawer v-model:open="hooksOpen">
      <DrawerContent>
        <div class="mx-auto flex min-h-0 w-full max-w-lg flex-col">
          <DrawerHeader>
            <DrawerTitle>{{ t("disableHooks") }}</DrawerTitle>
          </DrawerHeader>
          <div class="flex min-h-0 flex-col gap-1 overflow-y-auto px-4 pb-2">
            <label
              v-for="hook in hooks.data.value?.hooks ?? []"
              :key="hookKey(hook)"
              class="flex cursor-pointer items-center gap-2.5 rounded-lg px-2 py-2 text-sm"
            >
              <Checkbox
                :model-value="hooksDraft.has(hookKey(hook))"
                @update:model-value="toggleHook(hookKey(hook), $event)"
              />
              <span class="min-w-0 flex-1 truncate font-mono text-xs">
                {{ hook.class_name.split(".").pop() }} -> {{ hook.method_name }}({{
                  hook.argument_count >= 0 ? hook.argument_count : "…"
                }})
              </span>
            </label>
          </div>
          <DrawerFooter class="flex-row justify-end">
            <Button variant="outline" @click="hooksOpen = false">{{ t("cancel") }}</Button>
            <Button @click="saveHooks">{{ t("save") }}</Button>
          </DrawerFooter>
        </div>
      </DrawerContent>
    </Drawer>

    <ConfirmDialog
      v-model:open="confirmVold"
      :title="t('altVoldAppDataIsolation')"
      :description="t('voldWarning')"
      :confirm-label="t('okBtn')"
      destructive
      @confirm="saveSettings.mutate({ alt_vold_app_data_isolation: true })"
    />
    <ConfirmDialog
      v-model:open="confirmPrune"
      :title="t('clearUninstalled')"
      :description="t('clearUninstalledConfirm')"
      :confirm-label="t('okBtn')"
      @confirm="prune.mutate()"
    />
    <ConfirmDialog
      v-model:open="confirmReset"
      :title="t('resetConfig')"
      :description="t('resetConfigConfirm')"
      :confirm-label="t('resetConfig')"
      destructive
      @confirm="reset.mutate()"
    />
    <ConfirmDialog
      v-model:open="confirmClean"
      :title="t('forceCleanEnv')"
      :description="t('forceCleanEnvConfirm')"
      :confirm-label="t('forceCleanEnv')"
      destructive
      @confirm="cleanEnv.mutate()"
    />
  </div>
</template>
