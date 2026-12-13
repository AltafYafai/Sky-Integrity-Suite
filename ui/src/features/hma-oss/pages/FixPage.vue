<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { computed, ref } from "vue"

import { Button } from "@/components/ui/button"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"
import AppIcon from "@/core/components/AppIcon.vue"
import QueryState from "@/core/components/QueryState.vue"
import SectionCard from "@/core/components/SectionCard.vue"
import { notifySuccess } from "@/core/notify"

import { hmaOssApi } from "../api"
import { useHmaI18n } from "../i18n"
import { CONFIG_KEY, DIAGNOSE_KEY, STATUS_KEY, useDiagnoseQuery, useLabels } from "../queries"

const { t } = useHmaI18n()
const client = useQueryClient()
const diagnose = useDiagnoseQuery()
const labels = useLabels(computed(() => diagnose.data.value?.conflicts ?? []))

const pending = ref<{ package: string; migrate: boolean } | null>(null)

const migrate = useMutation({
  mutationFn: (packageName: string) => hmaOssApi.migrateConflict(packageName),
  meta: { errorTitle: () => t("fixTitle") },
  onSuccess: async (next) => {
    client.setQueryData(CONFIG_KEY, next)
    notifySuccess(t("migrateDone"))
  },
})
const uninstall = useMutation({
  mutationFn: (packageName: string) => hmaOssApi.uninstallConflict(packageName),
  meta: { errorTitle: () => t("uninstallOnly") },
  onSuccess: async () => {
    notifySuccess(t("migrateDone"))
    await client.invalidateQueries({ queryKey: DIAGNOSE_KEY })
    await client.invalidateQueries({ queryKey: STATUS_KEY })
  },
})

function ask(packageName: string, migrateData: boolean) {
  pending.value = { package: packageName, migrate: migrateData }
}

function confirmPending() {
  if (!pending.value) return
  const { package: pkg, migrate: doMigrate } = pending.value
  if (doMigrate) {
    migrate.mutate(pkg, {
      onSuccess: () => uninstall.mutate(pkg),
    })
  } else {
    uninstall.mutate(pkg)
  }
}
</script>

<template>
  <div class="flex flex-col gap-6">
    <p class="text-muted-foreground text-sm leading-6">{{ t("conflictsHelp") }}</p>
    <QueryState
      :loading="diagnose.isPending.value"
      :error="diagnose.error.value"
      @retry="diagnose.refetch()"
    >
      <div v-if="diagnose.data.value" class="flex flex-col gap-6">
        <SectionCard v-if="diagnose.data.value.conflicts.length">
          <div class="flex flex-col gap-4">
            <div
              v-for="pkg in diagnose.data.value.conflicts"
              :key="pkg"
              class="flex flex-wrap items-center gap-3"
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
              <span class="flex flex-wrap gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  :disabled="migrate.isPending.value || uninstall.isPending.value"
                  @click="ask(pkg, true)"
                >
                  {{ t("migrateUninstall") }}
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  :disabled="migrate.isPending.value || uninstall.isPending.value"
                  @click="ask(pkg, false)"
                >
                  {{ t("uninstallOnly") }}
                </Button>
              </span>
            </div>
          </div>
        </SectionCard>
        <p v-else class="text-muted-foreground text-sm">{{ t("noConflicts") }}</p>
      </div>
    </QueryState>

    <ConfirmDialog
      :open="pending !== null"
      :title="t('fixTitle')"
      :description="t('migrateConfirm')"
      :confirm-label="pending?.migrate ? t('migrateUninstall') : t('uninstallOnly')"
      destructive
      @update:open="(value) => (pending = value ? pending : null)"
      @confirm="confirmPending"
    />
  </div>
</template>
