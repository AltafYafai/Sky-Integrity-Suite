<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { Search } from "@lucide/vue"
import { computed, ref } from "vue"

import { Badge } from "@/components/ui/badge"
import { Checkbox } from "@/components/ui/checkbox"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import AppIcon from "@/core/components/AppIcon.vue"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"
import QueryState from "@/core/components/QueryState.vue"
import VirtualList from "@/core/components/VirtualList.vue"
import { notifySuccess } from "@/core/notify"

import { appConfigPatch, hmaOssApi } from "../api"
import AppEditor from "../components/AppEditor.vue"
import { useHmaI18n } from "../i18n"
import {
  CONFIG_KEY,
  STATUS_KEY,
  useAppsQuery,
  useConfigQuery,
  useLabels,
  usePresetsQuery,
  useStatusQuery,
} from "../queries"

const { t } = useHmaI18n()
const client = useQueryClient()
const status = useStatusQuery()
const config = useConfigQuery()
const apps = useAppsQuery()
const presets = usePresetsQuery()

const query = ref("")
const editing = ref<string | null>(null)
const riskyPending = ref<string | null>(null)
const bypassRisky = ref(false)
const BYPASS_KEY = "hma-oss/bypass-risky-warning"

interface Row {
  packageName: string
  system: boolean
  scoped: boolean
  whitelist: boolean
  /** Covered by the auto-applied default config, so already hidden. */
  viaDefault: boolean
}

const appList = computed(() => apps.data.value?.apps ?? [])
const names = computed(() => {
  const set = new Set<string>(appList.value.map((app) => app.package_name))
  for (const pkg of Object.keys(config.data.value?.scope ?? {})) set.add(pkg)
  return [...set]
})
const labels = useLabels(names)

const rows = computed<Row[]>(() => {
  const scope = config.data.value?.scope ?? {}
  // The service materializes the default config into scope for apps
  // installed while it is set, so unscoped apps are already covered.
  const hasDefault = config.data.value?.default_config != null
  const byName = new Map<string, Row>()
  for (const app of appList.value) {
    const scoped = app.package_name in scope
    byName.set(app.package_name, {
      packageName: app.package_name,
      system: app.system,
      scoped,
      whitelist: scope[app.package_name]?.use_whitelist ?? false,
      viaDefault: hasDefault && !scoped,
    })
  }
  for (const packageName of Object.keys(scope)) {
    if (!byName.has(packageName)) {
      byName.set(packageName, {
        packageName,
        system: false,
        scoped: true,
        whitelist: scope[packageName]?.use_whitelist ?? false,
        viaDefault: false,
      })
    }
  }
  const needle = query.value.trim().toLowerCase()
  const labelOf = (row: Row) => labels.value.get(row.packageName) ?? row.packageName
  return [...byName.values()]
    .filter(
      (row) =>
        !needle ||
        row.packageName.toLowerCase().includes(needle) ||
        labelOf(row).toLowerCase().includes(needle),
    )
    .sort((a, b) => {
      if (a.scoped !== b.scoped) return a.scoped ? -1 : 1
      return labelOf(a).localeCompare(labelOf(b))
    })
})

const riskyPackages = computed(() => {
  const risky = new Set(["com.google.android.gms", "com.google.android.gsf", "com.android.vending"])
  for (const preset of presets.data.value?.app_presets ?? []) {
    if (preset.name === "root_apps") {
      for (const pkg of preset.packages) risky.add(pkg)
    }
  }
  return risky
})

function openApp(packageName: string) {
  const bypass = sessionStorage.getItem(BYPASS_KEY) === "1"
  if (
    riskyPackages.value.has(packageName) &&
    !bypass &&
    !(packageName in (config.data.value?.scope ?? {}))
  ) {
    riskyPending.value = packageName
    return
  }
  editing.value = packageName
}

function confirmRisky() {
  if (bypassRisky.value) sessionStorage.setItem(BYPASS_KEY, "1")
  if (riskyPending.value) editing.value = riskyPending.value
  riskyPending.value = null
}

function applyConfig(next: Awaited<ReturnType<typeof hmaOssApi.config>>) {
  client.setQueryData(CONFIG_KEY, next)
  void client.invalidateQueries({ queryKey: STATUS_KEY })
}

const save = useMutation({
  mutationFn: (request: {
    packageName: string
    enabled: boolean
    config: Parameters<typeof appConfigPatch>[0]
  }) =>
    request.enabled
      ? hmaOssApi.scopeSet(request.packageName, appConfigPatch(request.config))
      : hmaOssApi.scopeRemove(request.packageName),
  meta: { errorTitle: () => t("appsTitle") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})
const remove = useMutation({
  mutationFn: (packageName: string) => hmaOssApi.scopeRemove(packageName),
  meta: { errorTitle: () => t("removeRule") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})

const loading = computed(
  () => status.isPending.value || config.isPending.value || apps.isPending.value,
)
const error = computed(() => status.error.value ?? config.error.value ?? apps.error.value)
const editingConfig = computed(() =>
  editing.value ? (config.data.value?.scope[editing.value] ?? null) : null,
)
</script>

<template>
  <div class="flex flex-col gap-4">
    <p class="text-muted-foreground text-sm leading-6">{{ t("appsHelp") }}</p>
    <InputGroup>
      <InputGroupAddon><Search /></InputGroupAddon>
      <InputGroupInput
        v-model="query"
        :placeholder="t('searchApps')"
        :aria-label="t('searchApps')"
      />
    </InputGroup>
    <QueryState :loading="loading" :error="error" @retry="status.refetch()">
      <VirtualList
        :items="rows"
        :item-key="(row: Row) => row.packageName"
        :estimate-size="64"
        window-scroll
      >
        <template #default="{ item }">
          <button
            type="button"
            class="state-layer hover:bg-accent grid w-full cursor-pointer grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-3 rounded-lg px-3 py-2.5 text-start"
            @click="openApp(item.packageName)"
          >
            <AppIcon :package-name="item.packageName" :label="labels.get(item.packageName)" />
            <span class="flex min-w-0 flex-col">
              <span class="truncate text-sm font-medium">
                {{ labels.get(item.packageName) ?? item.packageName }}
              </span>
              <span class="text-muted-foreground truncate font-mono text-xs">
                {{ item.packageName }}
              </span>
            </span>
            <span class="flex flex-wrap justify-end gap-1">
              <Badge v-if="item.scoped" variant="default">
                {{ item.whitelist ? t("whitelist") : t("hasRule") }}
              </Badge>
              <Badge v-else-if="item.viaDefault" variant="secondary">
                {{ t("defaultRule") }}
              </Badge>
              <Badge v-if="item.system" variant="secondary">{{ t("systemApp") }}</Badge>
            </span>
          </button>
        </template>
      </VirtualList>
    </QueryState>

    <AppEditor
      v-if="editing && config.data.value"
      :open="editing !== null"
      :package-name="editing"
      :label="labels.get(editing) ?? editing"
      mode="single"
      :config="config.data.value"
      :initial="editingConfig"
      :initial-enabled="editingConfig !== null"
      :apps="appList"
      :labels="labels"
      :global-alt-vold="config.data.value.alt_vold_app_data_isolation"
      :global-disable-activity-launch-protection="
        config.data.value.disable_activity_launch_protection
      "
      @update:open="(value) => (editing = value ? editing : null)"
      @save="(result) => save.mutate({ packageName: editing!, ...result })"
      @remove="remove.mutate(editing!)"
    />

    <ConfirmDialog
      :open="riskyPending !== null"
      :title="t('riskyTitle')"
      :description="t('riskyDesc', { package: riskyPending ?? '' })"
      :confirm-label="t('okBtn')"
      @update:open="(value) => (riskyPending = value ? riskyPending : null)"
      @confirm="confirmRisky"
    >
      <template #description>
        <div class="flex flex-col gap-3 whitespace-pre-line">
          <span>{{ t("riskyDesc", { package: riskyPending ?? "" }) }}</span>
          <label class="flex cursor-pointer items-center gap-2 text-sm">
            <Checkbox v-model="bypassRisky" />
            {{ t("dontShowAgain") }}
          </label>
        </div>
      </template>
    </ConfirmDialog>
  </div>
</template>
