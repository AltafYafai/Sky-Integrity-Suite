import { useQuery } from "@tanstack/vue-query"

import { zygiskApi } from "./api"

export const BUNDLED_KEY = ["zygisk", "bundled"] as const

export function useBundledQuery() {
  return useQuery({ queryKey: BUNDLED_KEY, queryFn: zygiskApi.bundled, shallow: true })
}
