<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { Plus } from "@lucide/vue"
import { computed, ref } from "vue"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { notifySuccess } from "@/core/notify"

import { hmaOssApi, type HmaTemplate } from "../api"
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

const editing = ref<string | null>(null)
const creating = ref(false)

const entries = computed(() =>
  Object.entries(config.data.value?.templates ?? {}).sort(([a], [b]) => a.localeCompare(b)),
)
const appNames = computed(() => apps.data.value?.apps.map((app) => app.package_name) ?? [])
const labels = useLabels(appNames)

function applyConfig(next: Awaited<ReturnType<typeof hmaOssApi.templateSet>>) {
  client.setQueryData(CONFIG_KEY, next)
  void client.invalidateQueries({ queryKey: STATUS_KEY })
  void client.invalidateQueries({ queryKey: APPS_KEY })
}

const save = useMutation({
  mutationFn: (request: { name: string; template: HmaTemplate }) =>
    hmaOssApi.templateSet(request.name, request.template),
  meta: { errorTitle: () => t("templatesTitle") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})
const remove = useMutation({
  mutationFn: (name: string) => hmaOssApi.templateDelete(name),
  meta: { errorTitle: () => t("deleteTemplate") },
  onSuccess: (next) => {
    applyConfig(next)
    notifySuccess(t("saved"))
  },
})

const editorOpen = computed({
  get: () => creating.value || editing.value !== null,
  set: (value: boolean) => {
    if (!value) {
      creating.value = false
      editing.value = null
    }
  },
})
const editorInitial = computed<HmaTemplate | null>(() =>
  editing.value ? (config.data.value?.templates[editing.value] ?? null) : null,
)
</script>

<template>
  <div class="flex flex-col gap-6">
    <div class="flex items-start justify-between gap-3">
      <p class="text-muted-foreground min-w-0 text-sm leading-6">{{ t("templatesHelp") }}</p>
      <Button size="sm" @click="creating = true"> <Plus /> {{ t("createTemplate") }} </Button>
    </div>
    <QueryState
      :loading="config.isPending.value || apps.isPending.value"
      :error="config.error.value ?? apps.error.value"
      @retry="config.refetch()"
    >
      <SectionCard v-if="entries.length">
        <div class="flex flex-col">
          <button
            v-for="[name, template] in entries"
            :key="name"
            type="button"
            class="state-layer hover:bg-accent flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 text-start"
            @click="editing = name"
          >
            <span class="min-w-0 flex-1">
              <span class="block truncate text-sm font-medium [overflow-wrap:anywhere]">
                {{ name }}
              </span>
              <span class="text-muted-foreground text-xs">
                {{ template.app_list.length }}
              </span>
            </span>
            <Badge variant="secondary">
              {{ template.is_whitelist ? t("whitelist") : t("blacklist") }}
            </Badge>
          </button>
        </div>
      </SectionCard>
      <p v-else class="text-muted-foreground text-sm">{{ t("noTemplates") }}</p>
    </QueryState>

    <TemplateEditor
      v-if="config.data.value && apps.data.value"
      v-model:open="editorOpen"
      :name="creating ? null : editing"
      :initial="editorInitial"
      :apps="apps.data.value.apps"
      :labels="labels"
      @save="(name, template) => save.mutate({ name, template })"
      @remove="editing && remove.mutate(editing)"
    />
  </div>
</template>
