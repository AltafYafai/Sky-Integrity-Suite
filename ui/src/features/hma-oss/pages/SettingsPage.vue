<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { ref, watch } from "vue"

import { Button } from "@/components/ui/button"
import { Field, FieldContent, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Switch } from "@/components/ui/switch"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { notifySuccess } from "@/core/notify"

import { hmaOssApi, type HmaSettingsPatch } from "../api"
import { useHmaI18n } from "../i18n"
import { CONFIG_KEY, useConfigQuery } from "../queries"

const { t } = useHmaI18n()
const client = useQueryClient()
const config = useConfigQuery()

const maxLogSize = ref("512")
watch(
  () => config.data.value?.max_log_size,
  (value) => {
    if (value !== undefined) maxLogSize.value = String(value)
  },
  { immediate: true },
)

const save = useMutation({
  mutationFn: (patch: HmaSettingsPatch) => hmaOssApi.settings(patch),
  meta: { errorTitle: () => t("settingsTitle") },
  onSuccess: (next) => {
    client.setQueryData(CONFIG_KEY, next)
    notifySuccess(t("saved"))
  },
})

const booleanRows = [
  ["force_mount_data", "forceMountData"],
  ["disable_activity_launch_protection", "disableActivityLaunchProtection"],
  ["alt_app_data_isolation", "altAppDataIsolation"],
  ["alt_vold_app_data_isolation", "altVoldAppDataIsolation"],
  ["skip_system_app_data_isolation", "skipSystemAppDataIsolation"],
  ["detail_log", "detailLog"],
  ["error_only_log", "errorOnlyLog"],
] as const

function saveMaxLogSize() {
  const value = Number.parseInt(maxLogSize.value, 10)
  if (Number.isInteger(value) && value >= 16 && value <= 4096) {
    save.mutate({ max_log_size: value })
  }
}
</script>

<template>
  <div class="flex flex-col gap-6">
    <p class="text-muted-foreground text-sm leading-6">{{ t("settingsHelp") }}</p>
    <QueryState
      :loading="config.isPending.value"
      :error="config.error.value"
      @retry="config.refetch()"
    >
      <SectionCard v-if="config.data.value">
        <div class="flex flex-col gap-4">
          <Field v-for="[key, labelKey] in booleanRows" :key="key" orientation="horizontal">
            <FieldContent class="flex-row items-center justify-between">
              <FieldLabel>{{ t(labelKey) }}</FieldLabel>
              <Switch
                :model-value="config.data.value[key]"
                :disabled="save.isPending.value"
                @update:model-value="save.mutate({ [key]: $event })"
              />
            </FieldContent>
          </Field>

          <div class="flex flex-col gap-2">
            <Label for="hma-max-log">{{ t("maxLogSize") }}</Label>
            <div class="flex gap-2">
              <Input id="hma-max-log" v-model="maxLogSize" inputmode="numeric" class="max-w-40" />
              <Button variant="outline" :disabled="save.isPending.value" @click="saveMaxLogSize">
                {{ t("save") }}
              </Button>
            </div>
          </div>
        </div>
      </SectionCard>
    </QueryState>
  </div>
</template>
