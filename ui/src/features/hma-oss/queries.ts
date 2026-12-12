import { useQuery } from "@tanstack/vue-query"
import { computed, type Ref } from "vue"

import { bridge } from "@/core/bridge"

import { hmaOssApi } from "./api"

export const STATUS_KEY = ["hma-oss", "status"] as const
export const CONFIG_KEY = ["hma-oss", "config"] as const
export const APPS_KEY = ["hma-oss", "apps"] as const
export const LOGS_KEY = ["hma-oss", "logs"] as const

export function useStatusQuery() {
  return useQuery({ queryKey: STATUS_KEY, queryFn: hmaOssApi.status, shallow: true })
}

export function useConfigQuery() {
  return useQuery({ queryKey: CONFIG_KEY, queryFn: hmaOssApi.config, shallow: true })
}

export function useAppsQuery() {
  return useQuery({ queryKey: APPS_KEY, queryFn: hmaOssApi.apps, shallow: true })
}

export function useLogsQuery() {
  return useQuery({ queryKey: LOGS_KEY, queryFn: () => hmaOssApi.logs(300), shallow: true })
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
