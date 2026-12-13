<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { computed, ref } from "vue"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import AppIcon from "@/core/components/AppIcon.vue"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"
import QueryState from "@/core/components/QueryState.vue"
import { notifySuccess } from "@/core/notify"

import { hmaOssApi } from "../api"
import { useHmaI18n } from "../i18n"
import {
  LOGS_KEY,
  STATS_KEY,
  useAppsQuery,
  useLabels,
  useLogsQuery,
  useStatsQuery,
} from "../queries"

const { t } = useHmaI18n()
const client = useQueryClient()
const tab = ref<"logs" | "stats">("logs")
const level = ref(0)
const reverse = ref(true)
const confirmClear = ref(false)
const confirmClearStats = ref(false)

const logs = useLogsQuery(level, reverse)
const stats = useStatsQuery()
const apps = useAppsQuery()
const appNames = computed(() =>
  (stats.data.value?.entries ?? []).map((entry) => entry.package_name),
)
const labels = useLabels(appNames)
const installed = computed(
  () => new Set((apps.data.value?.apps ?? []).map((app) => app.package_name)),
)

const levelBadge = (entryLevel: string) =>
  entryLevel === "ERROR" ? "destructive" : entryLevel === "WARN" ? "secondary" : "outline"

const clearLogs = useMutation({
  mutationFn: () => hmaOssApi.logsClear(),
  meta: { errorTitle: () => t("clearLogs") },
  onSuccess: async () => {
    notifySuccess(t("saved"))
    await client.invalidateQueries({ queryKey: LOGS_KEY })
  },
})
const clearStats = useMutation({
  mutationFn: () => hmaOssApi.statsClear(),
  meta: { errorTitle: () => t("clearStats") },
  onSuccess: (next) => {
    client.setQueryData(STATS_KEY, next)
    notifySuccess(t("saved"))
  },
})

function saveLogs() {
  const entries = logs.data.value?.entries ?? []
  const text = [
    `HMA-OSS logs exported ${new Date().toISOString()}`,
    "",
    ...[...entries].reverse().map((e) => `[${e.level}] <${e.date}> (${e.tag}) ${e.message}`),
  ].join("\n")
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }))
  const anchor = document.createElement("a")
  anchor.href = url
  const stamp = new Date().toISOString().replace(/[:.]/g, "-")
  anchor.download = `HMA-OSS_logs_${stamp}.log`
  anchor.click()
  URL.revokeObjectURL(url)
}

const levelOptions = [
  { value: 0, label: "filterAll" },
  { value: 1, label: "logInfoPlus" },
  { value: 2, label: "logWarnPlus" },
  { value: 3, label: "logErrorOnly" },
] as const
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex gap-1" role="tablist" :aria-label="t('nav.logs')">
      <Button
        size="sm"
        :variant="tab === 'logs' ? 'default' : 'outline'"
        role="tab"
        :aria-selected="tab === 'logs'"
        @click="tab = 'logs'"
      >
        {{ t("logsTab") }}
      </Button>
      <Button
        size="sm"
        :variant="tab === 'stats' ? 'default' : 'outline'"
        role="tab"
        :aria-selected="tab === 'stats'"
        @click="tab = 'stats'"
      >
        {{ t("statsTab") }}
      </Button>
    </div>

    <template v-if="tab === 'logs'">
      <div class="flex flex-wrap items-center gap-2">
        <div class="flex flex-wrap gap-1" role="group" :aria-label="t('loggingLevel')">
          <Button
            v-for="option in levelOptions"
            :key="option.value"
            size="sm"
            :variant="level === option.value ? 'default' : 'outline'"
            @click="level = option.value"
          >
            {{ t(option.label) }}
          </Button>
        </div>
        <Button size="sm" variant="outline" :aria-pressed="reverse" @click="reverse = !reverse">
          {{ t("reverseOrder") }}: {{ reverse ? t("yes") : t("no") }}
        </Button>
      </div>
      <div class="flex flex-wrap gap-2">
        <Button variant="outline" size="sm" @click="logs.refetch()">
          {{ t("refresh") }}
        </Button>
        <Button variant="outline" size="sm" @click="saveLogs">
          {{ t("saveLogs") }}
        </Button>
        <Button variant="outline" size="sm" @click="confirmClear = true">
          {{ t("clearLogs") }}
        </Button>
      </div>
      <QueryState :loading="logs.isPending.value" :error="logs.error.value" @retry="logs.refetch()">
        <div v-if="logs.data.value?.entries.length" class="flex flex-col gap-1">
          <div
            v-for="(entry, index) in logs.data.value.entries"
            :key="index"
            class="grid grid-cols-[auto_minmax(0,1fr)] items-start gap-2 rounded-lg border px-3 py-2"
          >
            <Badge :variant="levelBadge(entry.level)">{{ entry.level }}</Badge>
            <div class="min-w-0">
              <p class="text-muted-foreground font-mono text-xs">
                {{ entry.date }} · {{ entry.tag }}
              </p>
              <p class="text-sm whitespace-pre-wrap break-words">{{ entry.message }}</p>
            </div>
          </div>
        </div>
        <p v-else class="text-muted-foreground text-sm">{{ t("noLogs") }}</p>
      </QueryState>
    </template>

    <template v-else>
      <div class="flex flex-wrap gap-2">
        <Button variant="outline" size="sm" @click="stats.refetch()">
          {{ t("refresh") }}
        </Button>
        <Button variant="outline" size="sm" @click="confirmClearStats = true">
          {{ t("clearStats") }}
        </Button>
      </div>
      <QueryState
        :loading="stats.isPending.value"
        :error="stats.error.value"
        @retry="stats.refetch()"
      >
        <div v-if="stats.data.value?.entries.length" class="flex flex-col gap-1">
          <div
            class="text-muted-foreground grid grid-cols-[minmax(0,1fr)_repeat(6,minmax(2.5rem,auto))] items-center gap-2 px-3 text-xs"
          >
            <span>{{ t("appsTitle") }}</span>
            <span class="text-end">{{ t("colPackageManager") }}</span>
            <span class="text-end">{{ t("colActivityLaunch") }}</span>
            <span class="text-end">{{ t("colInstaller") }}</span>
            <span class="text-end">{{ t("colSettings") }}</span>
            <span class="text-end">{{ t("colOthers") }}</span>
            <span class="text-end">{{ t("colTotal") }}</span>
          </div>
          <div
            v-for="entry in stats.data.value.entries"
            :key="entry.package_name"
            class="grid grid-cols-[minmax(0,1fr)_repeat(6,minmax(2.5rem,auto))] items-center gap-2 rounded-lg border px-3 py-2"
            :class="{ 'opacity-50': apps.data.value && !installed.has(entry.package_name) }"
          >
            <span class="flex min-w-0 items-center gap-2">
              <AppIcon :package-name="entry.package_name" :label="labels.get(entry.package_name)" />
              <span class="min-w-0">
                <span class="block truncate text-sm font-medium">
                  {{ labels.get(entry.package_name) ?? entry.package_name }}
                </span>
                <span class="text-muted-foreground block truncate font-mono text-xs">
                  {{ entry.package_name }}
                </span>
              </span>
            </span>
            <span class="text-end tabular-nums">{{ entry.package_manager }}</span>
            <span class="text-end tabular-nums">{{ entry.activity_launch }}</span>
            <span class="text-end tabular-nums">{{ entry.installer }}</span>
            <span class="text-end tabular-nums">{{ entry.settings }}</span>
            <span class="text-end tabular-nums">{{ entry.others }}</span>
            <span class="text-end font-medium tabular-nums">{{ entry.total }}</span>
          </div>
        </div>
        <p v-else class="text-muted-foreground text-sm">{{ t("noLogs") }}</p>
      </QueryState>
    </template>

    <ConfirmDialog
      v-model:open="confirmClear"
      :title="t('clearLogs')"
      :description="t('clearLogsConfirm')"
      :confirm-label="t('clearLogs')"
      destructive
      @confirm="clearLogs.mutate()"
    />
    <ConfirmDialog
      v-model:open="confirmClearStats"
      :title="t('clearStats')"
      :description="t('clearLogsConfirm')"
      :confirm-label="t('clearStats')"
      destructive
      @confirm="clearStats.mutate()"
    />
  </div>
</template>
