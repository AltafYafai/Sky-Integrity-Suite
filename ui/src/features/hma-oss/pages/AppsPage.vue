<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { Search } from "@lucide/vue"
import { computed, ref } from "vue"

import { Badge } from "@/components/ui/badge"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import AppIcon from "@/core/components/AppIcon.vue"
import QueryState from "@/core/components/QueryState.vue"
import VirtualList from "@/core/components/VirtualList.vue"
import { notifySuccess } from "@/core/notify"

import { hmaOssApi } from "../api"
import AppEditor from "../components/AppEditor.vue"
import { useHmaI18n } from "../i18n"
import {
  CONFIG_KEY,
  STATUS_KEY,
  useAppsQuery,
  useConfigQuery,
  useLabels,
  useStatusQuery,
} from "../queries"

const { t } = useHmaI18n()
const client = useQueryClient()
const status = useStatusQuery()
const config = useConfigQuery()
const apps = useAppsQuery()

const query = ref("")
const editing = ref<string | null>(null)

interface Row {
  packageName: string
  system: boolean
  scoped: boolean
  whitelist: boolean
}

const rows = computed<Row[]>(() => {
  const scope = config.data.value?.scope ?? {}
  const catalog = apps.data.value?.apps ?? []
  const byName = new Map<string, Row>()
  for (const app of catalog) {
    byName.set(app.package_name, {
      packageName: app.package_name,
      system: app.system,
      scoped: app.package_name in scope,
      whitelist: scope[app.package_name]?.use_whitelist ?? false,
    })
  }
  for (const packageName of Object.keys(scope)) {
    if (!byName.has(packageName)) {
      byName.set(packageName, {
        packageName,
        system: false,
        scoped: true,
        whitelist: scope[packageName]?.use_whitelist ?? false,
      })
    }
  }
  const needle = query.value.trim().toLowerCase()
  return [...byName.values()]
    .filter(
      (row) =>
        !needle ||
        row.packageName.toLowerCase().includes(needle) ||
        (labels.value.get(row.packageName) ?? "").toLowerCase().includes(needle),
    )
    .sort((a, b) =>
      a.scoped === b.scoped ? a.packageName.localeCompare(b.packageName) : a.scoped ? -1 : 1,
    )
})

const names = computed(() => rows.value.map((row) => row.packageName))
const labels = useLabels(names)

function applyConfig(next: Awaited<ReturnType<typeof hmaOssApi.config>>) {
  client.setQueryData(CONFIG_KEY, next)
  void client.invalidateQueries({ queryKey: STATUS_KEY })
}

const save = useMutation({
  mutationFn: (request: { packageName: string; patch: Parameters<typeof hmaOssApi.scopeSet>[1] }) =>
    hmaOssApi.scopeSet(request.packageName, request.patch),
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
            @click="editing = item.packageName"
          >
            <AppIcon :package-name="item.packageName" />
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
      :config="config.data.value"
      @update:open="(value) => (editing = value ? editing : null)"
      @save="(patch) => save.mutate({ packageName: editing!, patch })"
      @remove="remove.mutate(editing!)"
    />
  </div>
</template>
