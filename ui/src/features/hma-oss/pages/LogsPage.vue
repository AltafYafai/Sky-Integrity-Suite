<script setup lang="ts">
import { RefreshCw } from "@lucide/vue"

import { Button } from "@/components/ui/button"
import QueryState from "@/core/components/QueryState.vue"

import { useHmaI18n } from "../i18n"
import { useLogsQuery } from "../queries"

const { t } = useHmaI18n()
const logs = useLogsQuery()
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex items-center justify-between gap-3">
      <p class="text-muted-foreground text-sm">
        {{ logs.data.value ? logs.data.value.total_lines : "—" }}
      </p>
      <Button variant="outline" size="sm" @click="logs.refetch()">
        <RefreshCw /> {{ t("refresh") }}
      </Button>
    </div>
    <QueryState :loading="logs.isPending.value" :error="logs.error.value" @retry="logs.refetch()">
      <pre
        v-if="logs.data.value?.lines.length"
        class="bg-card overflow-x-auto rounded-lg p-4 font-mono text-xs leading-5 whitespace-pre"
        dir="ltr"
        >{{ logs.data.value.lines.join("\n") }}</pre>
      <p v-else class="text-muted-foreground text-sm">{{ t("noLogs") }}</p>
    </QueryState>
  </div>
</template>
