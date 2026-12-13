<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { computed, ref } from "vue"
import { RouterLink } from "vue-router"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"
import KeyValueList from "@/core/components/KeyValueList.vue"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { notifySuccess } from "@/core/notify"

import { hmaOssApi } from "../api"
import { useHmaI18n } from "../i18n"
import { CONFIG_KEY, STATUS_KEY, useDiagnoseQuery, useStatusQuery } from "../queries"

const { t } = useHmaI18n()
const client = useQueryClient()
const status = useStatusQuery()
const diagnose = useDiagnoseQuery()
const confirmDisable = ref(false)
const confirmRestore = ref(false)
const howToUseOpen = ref(false)

const data = computed(() => status.data.value)
const workModeKey = computed(() => {
  switch (data.value?.work_mode) {
    case "ok":
      return "workModeOk"
    case "no_hooks":
      return "workModeNoHooks"
    case "loading":
      return "workModeLoading"
    case "crashed":
      return "workModeCrashed"
    default:
      return "workModeUnknown"
  }
})
const rows = computed(() => {
  const current = data.value
  if (!current) return []
  return [
    { label: t("workMode"), value: t(workModeKey.value) },
    { label: t("moduleVersion"), value: current.module.version },
    { label: t("bundledVersion"), value: current.bundled_version },
    {
      label: t("moduleEnabled"),
      value: current.module.enabled ? t("yes") : t("no"),
    },
    { label: t("scopedApps"), value: current.scoped_apps },
    { label: t("templatesCount"), value: current.templates },
    { label: t("filterTotal"), value: current.filter_total },
    {
      label: t("configVersion"),
      value: current.config_version ?? "—",
    },
    { label: t("managerApp"), value: current.manager_installed ? t("yes") : t("no") },
    { label: t("dataDir"), value: current.data_dir, mono: true },
  ]
})
const mismatch = computed(
  () =>
    data.value !== undefined &&
    data.value.config_version !== null &&
    data.value.config_version !== data.value.expected_config_version,
)
const conflicts = computed(() => diagnose.data.value?.conflicts ?? [])

const toggleModule = useMutation({
  mutationFn: (enabled: boolean) => hmaOssApi.setModuleEnabled(enabled),
  meta: { errorTitle: () => t("workMode") },
  onSuccess: async () => {
    notifySuccess(t("saved"), t("rebootRequired"))
    await client.invalidateQueries({ queryKey: STATUS_KEY })
  },
})
const restore = useMutation({
  mutationFn: () => hmaOssApi.restoreBackup(),
  meta: { errorTitle: () => t("restoreBackup") },
  onSuccess: async (config) => {
    client.setQueryData(CONFIG_KEY, config)
    notifySuccess(t("saved"))
    await client.invalidateQueries({ queryKey: STATUS_KEY })
  },
})

function toggleModuleClick() {
  if (data.value?.module.enabled) confirmDisable.value = true
  else toggleModule.mutate(true)
}

const links = [
  { to: "/hma-oss/apps", key: "manageApps" },
  { to: "/hma-oss/templates", key: "manageTemplates" },
  { to: "/hma-oss/presets", key: "managePresets" },
  { to: "/hma-oss/bulk", key: "navBulk" },
  { to: "/hma-oss/logs", key: "nav.logs" },
  { to: "/hma-oss/backup", key: "navBackup" },
  { to: "/hma-oss/fix", key: "navFix" },
  { to: "/hma-oss/settings", key: "nav.settings" },
  { to: "/hma-oss/about", key: "navAbout" },
] as const
</script>

<template>
  <div class="flex flex-col gap-6">
    <QueryState
      :loading="status.isPending.value"
      :error="status.error.value"
      @retry="status.refetch()"
    >
      <div v-if="data && !data.module.installed" class="flex flex-col gap-6">
        <p class="text-muted-foreground text-sm leading-6">{{ t("notInstalled") }}</p>
      </div>
      <div v-else-if="data" class="flex flex-col gap-6">
        <SectionCard>
          <div class="flex flex-wrap items-center gap-2">
            <span class="text-sm font-medium">{{ t("workMode") }}</span>
            <Badge :variant="data.work_mode === 'ok' ? 'default' : 'secondary'">
              {{ t(workModeKey) }}
            </Badge>
            <Badge v-if="data.module.pending_update" variant="outline">
              {{ t("pendingUpdate") }}
            </Badge>
            <Badge v-if="conflicts.length" variant="destructive">
              {{ t("fixTitle") }}: {{ conflicts.length }}
            </Badge>
          </div>
          <p v-if="mismatch" class="text-destructive mt-3 text-sm leading-6">
            {{
              t("configVersionMismatch", {
                version: data.config_version,
                expected: data.expected_config_version,
              })
            }}
          </p>
          <p v-if="data.config_error" class="text-destructive mt-3 text-sm leading-6">
            {{ t("configError") }}: {{ data.config_error }}
          </p>
          <div class="mt-4">
            <KeyValueList :rows="rows" />
          </div>
        </SectionCard>

        <SectionCard>
          <div class="flex flex-col gap-2">
            <Button variant="outline" class="justify-start" @click="howToUseOpen = true">
              {{ t("howToUse") }}
            </Button>
            <Button
              v-for="link in links"
              :key="link.to"
              variant="outline"
              class="justify-between"
              as-child
            >
              <RouterLink :to="link.to">
                <span>{{ t(link.key) }}</span>
                <Badge v-if="link.to === '/hma-oss/fix' && conflicts.length" variant="destructive">
                  {{ conflicts.length }}
                </Badge>
              </RouterLink>
            </Button>
          </div>
        </SectionCard>

        <SectionCard>
          <div class="flex flex-wrap gap-2">
            <Button
              variant="outline"
              :disabled="toggleModule.isPending.value"
              @click="toggleModuleClick"
            >
              {{ data.module.enabled ? t("disableModule") : t("enableModule") }}
            </Button>
            <Button
              v-if="data.backup_present"
              variant="outline"
              :disabled="restore.isPending.value"
              @click="confirmRestore = true"
            >
              {{ t("restoreBackup") }}
            </Button>
          </div>
        </SectionCard>
      </div>
    </QueryState>

    <Dialog v-model:open="howToUseOpen">
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{{ t("howToUse") }}</DialogTitle>
          <DialogDescription class="flex flex-col gap-3 whitespace-pre-line">
            <span>{{ t("howToUse1") }}</span>
            <span>{{ t("howToUse2") }}</span>
            <span>{{ t("howToUse3") }}</span>
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button @click="howToUseOpen = false">{{ t("okBtn") }}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <ConfirmDialog
      v-model:open="confirmDisable"
      :title="t('disableModule')"
      :description="t('disableModuleConfirm')"
      :confirm-label="t('disableModule')"
      destructive
      @confirm="toggleModule.mutate(false)"
    />
    <ConfirmDialog
      v-model:open="confirmRestore"
      :title="t('restoreBackup')"
      :description="t('restoreBackupConfirm')"
      :confirm-label="t('restoreBackup')"
      destructive
      @confirm="restore.mutate()"
    />
  </div>
</template>
