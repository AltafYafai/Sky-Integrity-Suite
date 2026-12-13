<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { computed, ref } from "vue"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { notifySuccess } from "@/core/notify"

import { DEFAULT_APP_CONFIG, appConfigPatch, hmaOssApi, type HmaAppConfig } from "../api"
import AppEditor from "../components/AppEditor.vue"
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

const selected = ref<string[]>([])
const bulk = ref<{ enabled: boolean; config: HmaAppConfig } | null>(null)
const appsOpen = ref(false)
const editorOpen = ref(false)
const confirmApply = ref(false)

const appNames = computed(() => apps.data.value?.apps.map((app) => app.package_name) ?? [])
const labels = useLabels(appNames)
const items = computed<MultiSelectItem[]>(() =>
  (apps.data.value?.apps ?? []).map((app) => ({
    id: app.package_name,
    label: labels.value.get(app.package_name) ?? app.package_name,
    sub: app.package_name,
  })),
)

const apply = useMutation({
  mutationFn: () =>
    hmaOssApi.scopeBulkSet(
      selected.value,
      bulk.value?.enabled ? appConfigPatch(bulk.value.config) : null,
    ),
  meta: { errorTitle: () => t("bulkTitle") },
  onSuccess: async (next) => {
    client.setQueryData(CONFIG_KEY, next)
    await client.invalidateQueries({ queryKey: STATUS_KEY })
    await client.invalidateQueries({ queryKey: APPS_KEY })
    notifySuccess(t("saved"))
  },
})
</script>

<template>
  <div class="flex flex-col gap-6">
    <p class="text-muted-foreground text-sm leading-6">{{ t("bulkHelp") }}</p>
    <QueryState
      :loading="config.isPending.value || apps.isPending.value"
      :error="config.error.value ?? apps.error.value"
      @retry="config.refetch()"
    >
      <div v-if="config.data.value && apps.data.value" class="flex flex-col gap-6">
        <SectionCard :title="t('bulkApps')">
          <div class="flex items-center justify-between gap-3">
            <span class="text-sm">{{ t("itemsCount", { count: selected.length }) }}</span>
            <Button variant="outline" size="sm" @click="appsOpen = true">
              {{ t("selectApps") }}
            </Button>
          </div>
        </SectionCard>

        <SectionCard :title="t('bulkConfig')">
          <div class="flex items-center justify-between gap-3">
            <Badge :variant="bulk?.enabled ? 'default' : 'secondary'">
              {{ bulk?.enabled ? t("enabled") : t("disabled") }}
            </Badge>
            <Button variant="outline" size="sm" @click="editorOpen = true">
              {{ t("editSetting") }}
            </Button>
          </div>
        </SectionCard>

        <Button :disabled="!selected.length || apply.isPending.value" @click="confirmApply = true">
          {{ t("bulkApply", { count: selected.length }) }}
        </Button>
      </div>
    </QueryState>

    <AppMultiSelect
      v-model:open="appsOpen"
      v-model:checked="selected"
      :title="t('bulkApps')"
      :items="items"
    />
    <AppEditor
      v-if="editorOpen && config.data.value && apps.data.value"
      v-model:open="editorOpen"
      package-name="bulk_config"
      :label="t('bulkTitle')"
      mode="bulk"
      :config="config.data.value"
      :initial="bulk?.config ?? DEFAULT_APP_CONFIG"
      :initial-enabled="bulk?.enabled ?? false"
      :apps="apps.data.value.apps"
      :labels="labels"
      :global-alt-vold="config.data.value.alt_vold_app_data_isolation"
      :global-disable-activity-launch-protection="
        config.data.value.disable_activity_launch_protection
      "
      @save="(result) => (bulk = result)"
    />

    <ConfirmDialog
      v-model:open="confirmApply"
      :title="t('bulkTitle')"
      :description="t('bulkConfirm', { count: selected.length })"
      :confirm-label="t('bulkApply', { count: selected.length })"
      @confirm="apply.mutate()"
    />
  </div>
</template>
