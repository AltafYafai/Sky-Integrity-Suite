<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { computed, ref } from "vue"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Drawer, DrawerContent, DrawerHeader, DrawerTitle } from "@/components/ui/drawer"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import AppIcon from "@/core/components/AppIcon.vue"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { Search } from "@lucide/vue"
import { notifySuccess } from "@/core/notify"

import { hmaOssApi } from "../api"
import AppMultiSelect, { type MultiSelectItem } from "../components/AppMultiSelect.vue"
import { useHmaI18n } from "../i18n"
import {
  CONFIG_KEY,
  PRESETS_KEY,
  useAppsQuery,
  useConfigQuery,
  useLabels,
  usePresetsQuery,
} from "../queries"

const { t, dynamic } = useHmaI18n()
const client = useQueryClient()
const config = useConfigQuery()
const apps = useAppsQuery()
const presets = usePresetsQuery()

const detail = ref<{ kind: "app" | "settings"; name: string } | null>(null)
const detailQuery = ref("")
const ignoredOpen = ref(false)

const appNames = computed(() => apps.data.value?.apps.map((app) => app.package_name) ?? [])
const labels = useLabels(appNames)
const installed = computed(() => new Set(appNames.value))

const labelOf = (name: string) => dynamic(`presets.${name}`, name)

const ignoredItems = computed<MultiSelectItem[]>(() =>
  (apps.data.value?.apps ?? []).map((app) => ({
    id: app.package_name,
    label: labels.value.get(app.package_name) ?? app.package_name,
    sub: app.package_name,
  })),
)

const saveIgnored = useMutation({
  mutationFn: (packages: string[]) =>
    hmaOssApi.settings({ ignored_packages_for_presets: packages }),
  meta: { errorTitle: () => t("ignoredApps") },
  onSuccess: async (next) => {
    client.setQueryData(CONFIG_KEY, next)
    await client.invalidateQueries({ queryKey: PRESETS_KEY })
    notifySuccess(t("saved"))
  },
})

const detailMembers = computed(() => {
  const current = detail.value
  if (!current) return []
  if (current.kind === "settings") {
    const preset = presets.data.value?.settings_presets.find((entry) => entry.name === current.name)
    return preset?.items ?? []
  }
  return []
})
const detailPackages = computed(() => {
  const current = detail.value
  if (!current || current.kind !== "app") return []
  const needle = detailQuery.value.trim().toLowerCase()
  const members =
    presets.data.value?.app_presets.find((entry) => entry.name === current.name)?.packages ?? []
  return members.filter(
    (pkg) =>
      !needle ||
      pkg.toLowerCase().includes(needle) ||
      (labels.value.get(pkg) ?? "").toLowerCase().includes(needle),
  )
})
</script>

<template>
  <div class="flex flex-col gap-6">
    <div class="flex justify-end">
      <Button variant="outline" size="sm" @click="presets.refetch()">
        {{ t("refreshPresets") }}
      </Button>
    </div>
    <QueryState
      :loading="presets.isPending.value || config.isPending.value || apps.isPending.value"
      :error="presets.error.value ?? config.error.value ?? apps.error.value"
      @retry="presets.refetch()"
    >
      <div v-if="presets.data.value && config.data.value" class="flex flex-col gap-6">
        <SectionCard>
          <button
            type="button"
            class="state-layer hover:bg-accent flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 text-start"
            @click="ignoredOpen = true"
          >
            <span class="min-w-0 flex-1">
              <span class="block truncate text-sm font-medium">{{ t("ignoredApps") }}</span>
              <span class="text-muted-foreground block text-xs">{{ t("ignoredAppsDesc") }}</span>
            </span>
            <Badge variant="secondary">
              {{ config.data.value.ignored_packages_for_presets.length }}
            </Badge>
          </button>
        </SectionCard>

        <SectionCard :title="t('presetApps')">
          <div class="flex flex-col">
            <button
              v-for="preset in presets.data.value.app_presets"
              :key="preset.name"
              type="button"
              class="state-layer hover:bg-accent flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 text-start"
              @click="detail = { kind: 'app', name: preset.name }"
            >
              <span class="min-w-0 flex-1 truncate text-sm font-medium">
                {{ labelOf(preset.name) }}
              </span>
              <Badge variant="secondary">
                {{ t("presetMembers", { count: preset.packages.length }) }}
              </Badge>
            </button>
          </div>
        </SectionCard>

        <SectionCard :title="t('presetSettings')">
          <div class="flex flex-col">
            <button
              v-for="preset in presets.data.value.settings_presets"
              :key="preset.name"
              type="button"
              class="state-layer hover:bg-accent flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 text-start"
              @click="detail = { kind: 'settings', name: preset.name }"
            >
              <span class="min-w-0 flex-1 truncate text-sm font-medium">
                {{ labelOf(preset.name) }}
              </span>
              <Badge variant="secondary">{{ preset.items.length }}</Badge>
            </button>
          </div>
        </SectionCard>
      </div>
    </QueryState>

    <AppMultiSelect
      v-if="config.data.value"
      v-model:open="ignoredOpen"
      :title="t('ignoredApps')"
      :items="ignoredItems"
      :checked="config.data.value.ignored_packages_for_presets"
      @update:checked="saveIgnored.mutate($event)"
    />

    <Drawer :open="detail !== null" @update:open="(v) => (detail = v ? detail : null)">
      <DrawerContent>
        <div class="mx-auto flex min-h-0 w-full max-w-lg flex-col">
          <DrawerHeader>
            <DrawerTitle>{{ detail ? labelOf(detail.name) : "" }}</DrawerTitle>
          </DrawerHeader>
          <div v-if="detail?.kind === 'app'" class="flex min-h-0 flex-col gap-3 px-4 pb-4">
            <InputGroup>
              <InputGroupAddon><Search /></InputGroupAddon>
              <InputGroupInput
                v-model="detailQuery"
                :placeholder="t('searchApps')"
                :aria-label="t('searchApps')"
              />
            </InputGroup>
            <div class="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto">
              <div
                v-for="pkg in detailPackages"
                :key="pkg"
                class="flex items-center gap-3 rounded-lg px-2 py-2"
                :class="{ 'opacity-50': !installed.has(pkg) }"
              >
                <AppIcon :package-name="pkg" :label="labels.get(pkg)" />
                <span class="min-w-0 flex-1">
                  <span class="block truncate text-sm font-medium">
                    {{ labels.get(pkg) ?? pkg }}
                  </span>
                  <span class="text-muted-foreground block truncate font-mono text-xs">
                    {{ pkg }}
                  </span>
                </span>
                <Badge v-if="!installed.has(pkg)" variant="outline">
                  {{ t("notInstalledApp") }}
                </Badge>
              </div>
            </div>
          </div>
          <div v-else class="flex min-h-0 flex-col gap-1 overflow-y-auto px-4 pb-4">
            <div
              v-for="item in detailMembers"
              :key="`${item.database}.${item.name}`"
              class="flex items-center gap-2 rounded-lg border px-3 py-2.5"
            >
              <span class="min-w-0 flex-1">
                <span class="block truncate font-mono text-sm">{{ item.name }}</span>
                <span class="text-muted-foreground block truncate font-mono text-xs">
                  {{ item.value ?? "null" }}
                </span>
              </span>
              <Badge variant="secondary">{{
                dynamic(`database.${item.database}`, item.database)
              }}</Badge>
              <Badge v-if="item.connect_to_hook" variant="outline">
                {{ t("settingConnectToHook") }}
              </Badge>
            </div>
          </div>
        </div>
      </DrawerContent>
    </Drawer>
  </div>
</template>
