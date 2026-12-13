import { useQuery } from "@tanstack/vue-query"
import { computed, type Ref } from "vue"

import { bridge } from "@/core/bridge"

import { hmaOssApi } from "./api"

export const STATUS_KEY = ["hma-oss", "status"] as const
export const CONFIG_KEY = ["hma-oss", "config"] as const
export const APPS_KEY = ["hma-oss", "apps"] as const
export const LOGS_KEY = ["hma-oss", "logs"] as const
export const STATS_KEY = ["hma-oss", "stats"] as const
export const PRESETS_KEY = ["hma-oss", "presets"] as const
export const HOOKS_KEY = ["hma-oss", "hooks"] as const
export const DIAGNOSE_KEY = ["hma-oss", "diagnose"] as const

export function useStatusQuery() {
  return useQuery({ queryKey: STATUS_KEY, queryFn: hmaOssApi.status, shallow: true })
}

export function useConfigQuery() {
  return useQuery({ queryKey: CONFIG_KEY, queryFn: hmaOssApi.config, shallow: true })
}

export function useAppsQuery() {
  return useQuery({ queryKey: APPS_KEY, queryFn: hmaOssApi.apps, shallow: true })
}

export function useLogsQuery(level: Ref<number>, reverse: Ref<boolean>) {
  return useQuery({
    queryKey: computed(() => [...LOGS_KEY, level.value, reverse.value] as const),
    queryFn: () => hmaOssApi.logs(500, level.value, reverse.value),
    shallow: true,
  })
}

export function useStatsQuery() {
  return useQuery({ queryKey: STATS_KEY, queryFn: hmaOssApi.stats, shallow: true })
}

export function usePresetsQuery() {
  return useQuery({ queryKey: PRESETS_KEY, queryFn: hmaOssApi.presets, shallow: true })
}

export function useHooksQuery() {
  return useQuery({ queryKey: HOOKS_KEY, queryFn: hmaOssApi.hooks, shallow: true })
}

export function useDiagnoseQuery() {
  return useQuery({ queryKey: DIAGNOSE_KEY, queryFn: hmaOssApi.diagnose, shallow: true })
}

/** App labels from the root manager; apps it does not know keep their package name. */
export function useLabels(packages: Ref<readonly string[]>) {
  const query = useQuery({
    queryKey: computed(() => ["hma-oss", "labels", packages.value] as const),
    queryFn: async ({ queryKey, signal }) => {
      const info = await bridge().packagesInfo([...queryKey[2]], signal)
      return new Map(info.map((entry) => [entry.packageName, entry.label]))
    },
    enabled: computed(() => packages.value.length > 0),
    staleTime: Number.POSITIVE_INFINITY,
    placeholderData: (previous) => previous,
    shallow: true,
  })
  return computed<ReadonlyMap<string, string>>(() => query.data.value ?? new Map())
}
