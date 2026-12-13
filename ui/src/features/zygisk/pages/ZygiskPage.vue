<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { computed, ref } from "vue"

import { Button } from "@/components/ui/button"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"
import KeyValueList from "@/core/components/KeyValueList.vue"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { notifySuccess } from "@/core/notify"

import { zygiskApi, type BundledModule } from "../api"
import { useZygiskI18n } from "../i18n"
import { BUNDLED_KEY, useBundledQuery } from "../queries"

const { t, dynamic } = useZygiskI18n()
const client = useQueryClient()
const bundled = useBundledQuery()
const data = computed(() => bundled.data.value)

const confirmDisable = ref<BundledModule | null>(null)
const confirmInstall = ref<BundledModule | null>(null)

const titles: Record<string, string> = {
  zygisksu: "ZygiskNext",
  hma_oss_zygisk: "Hide My Applist (HMA-OSS)",
  "zygisk-detach": "zygisk-detach",
}

const providerRows = computed(() => {
  const current = data.value
  if (!current) return []
  return [
    {
      label: t("provider"),
      value: current.zygisk_next_active
        ? t("providerNext")
        : current.manager
          ? t("providerManager")
          : "—",
    },
    {
      label: t("manager"),
      value: current.manager
        ? dynamic(`managerKind.${current.manager.kind}`, current.manager.kind)
        : "—",
    },
    { label: t("managerVersion"), value: current.manager?.version },
    {
      label: t("zygiskNextActive"),
      value: current.zygisk_next_active ? t("yes") : t("no"),
    },
    {
      label: t("zygiskModules"),
      value: current.zygisk_modules.length ? current.zygisk_modules.join(", ") : "—",
      mono: true,
    },
  ]
})

function moduleRows(module: BundledModule) {
  return [
    { label: t("installed"), value: module.installed ? t("yes") : t("no") },
    { label: t("enabled"), value: module.enabled ? t("yes") : t("no") },
    { label: t("version"), value: module.version },
    { label: t("bundledVersion"), value: module.bundled_version },
    { label: t("bundlePresent"), value: module.bundle_present ? t("yes") : t("no") },
    ...(module.update_pending ? [{ label: t("updatePending"), value: t("rebootRequired") }] : []),
    ...(module.remove_pending ? [{ label: t("removePending"), value: t("rebootRequired") }] : []),
  ]
}

function applyStatus(next: Awaited<ReturnType<typeof zygiskApi.bundled>>) {
  client.setQueryData(BUNDLED_KEY, next)
}

const toggle = useMutation({
  mutationFn: (request: { id: string; enabled: boolean }) =>
    zygiskApi.setEnabled(request.id, request.enabled),
  meta: { errorTitle: () => t("provider") },
  onSuccess: (next) => {
    applyStatus(next)
    notifySuccess(t("saved"), t("rebootRequired"))
  },
})
const install = useMutation({
  mutationFn: (id: string) => zygiskApi.install(id),
  meta: { errorTitle: () => t("install") },
  onSuccess: (next) => {
    applyStatus(next)
    notifySuccess(t("saved"), t("rebootRequired"))
  },
})

function toggleClick(module: BundledModule) {
  if (module.enabled) confirmDisable.value = module
  else toggle.mutate({ id: module.id, enabled: true })
}
</script>

<template>
  <div class="flex flex-col gap-6">
    <p class="text-muted-foreground text-sm leading-6">{{ t("providerHelp") }}</p>
    <p class="text-muted-foreground text-sm leading-6">{{ t("bundledHelp") }}</p>
    <QueryState
      :loading="bundled.isPending.value"
      :error="bundled.error.value"
      @retry="bundled.refetch()"
    >
      <div v-if="data" class="flex flex-col gap-6">
        <SectionCard>
          <KeyValueList :rows="providerRows" />
        </SectionCard>

        <SectionCard
          v-for="module in data.modules"
          :key="module.id"
          :title="titles[module.id] ?? module.id"
        >
          <KeyValueList :rows="moduleRows(module)" />
          <div class="mt-4 flex flex-wrap gap-2">
            <Button
              variant="outline"
              :disabled="!module.installed || toggle.isPending.value"
              @click="toggleClick(module)"
            >
              {{ module.enabled ? t("disable") : t("enable") }}
            </Button>
            <Button
              variant="outline"
              :disabled="!module.bundle_present || install.isPending.value"
              @click="confirmInstall = module"
            >
              {{ module.installed ? t("reinstall") : t("install") }}
            </Button>
          </div>
        </SectionCard>
      </div>
    </QueryState>

    <ConfirmDialog
      :open="confirmDisable !== null"
      :title="`${t('disable')} — ${confirmDisable ? (titles[confirmDisable.id] ?? confirmDisable.id) : ''}`"
      :description="t('disableConfirm')"
      :confirm-label="t('disable')"
      destructive
      @update:open="(value) => (confirmDisable = value ? confirmDisable : null)"
      @confirm="confirmDisable && toggle.mutate({ id: confirmDisable.id, enabled: false })"
    />
    <ConfirmDialog
      :open="confirmInstall !== null"
      :title="`${t('install')} — ${confirmInstall ? (titles[confirmInstall.id] ?? confirmInstall.id) : ''}`"
      :description="t('installConfirm')"
      :confirm-label="t('install')"
      @update:open="(value) => (confirmInstall = value ? confirmInstall : null)"
      @confirm="confirmInstall && install.mutate(confirmInstall.id)"
    />
  </div>
</template>
