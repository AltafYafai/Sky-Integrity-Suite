<script setup lang="ts">
import { Search } from "@lucide/vue"
import { computed, ref, watch } from "vue"

import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"

import { useHmaI18n } from "../i18n"

export interface MultiSelectItem {
  id: string
  label: string
  sub?: string
}

const props = defineProps<{
  title: string
  items: readonly MultiSelectItem[]
}>()
const open = defineModel<boolean>("open", { required: true })
const checked = defineModel<string[]>("checked", { required: true })
const { t } = useHmaI18n()

const query = ref("")
const draft = ref<Set<string>>(new Set())

watch(
  () => open.value,
  (isOpen) => {
    if (isOpen) {
      draft.value = new Set(checked.value)
      query.value = ""
    }
  },
  { immediate: true },
)

const visible = computed(() => {
  const needle = query.value.trim().toLowerCase()
  return props.items.filter(
    (item) =>
      !needle ||
      item.label.toLowerCase().includes(needle) ||
      item.id.toLowerCase().includes(needle),
  )
})

function toggle(id: string, value: boolean | "indeterminate") {
  const next = new Set(draft.value)
  if (value === true) next.add(id)
  else next.delete(id)
  draft.value = next
}

function confirm() {
  checked.value = [...draft.value]
  open.value = false
}
</script>

<template>
  <Drawer v-model:open="open">
    <DrawerContent>
      <div class="mx-auto flex min-h-0 w-full max-w-lg flex-col">
        <DrawerHeader>
          <DrawerTitle>{{ title }}</DrawerTitle>
        </DrawerHeader>
        <div class="flex min-h-0 flex-col gap-3 px-4 pb-2">
          <InputGroup>
            <InputGroupAddon><Search /></InputGroupAddon>
            <InputGroupInput
              v-model="query"
              :placeholder="t('searchApps')"
              :aria-label="t('searchApps')"
            />
          </InputGroup>
          <div class="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto">
            <label
              v-for="item in visible"
              :key="item.id"
              class="flex cursor-pointer items-center gap-2.5 rounded-lg px-2 py-2 text-sm"
            >
              <Checkbox
                :model-value="draft.has(item.id)"
                @update:model-value="toggle(item.id, $event)"
              />
              <span class="min-w-0 flex-1">
                <span class="block truncate">{{ item.label }}</span>
                <span
                  v-if="item.sub && item.sub !== item.label"
                  class="text-muted-foreground block truncate font-mono text-xs"
                >
                  {{ item.sub }}
                </span>
              </span>
            </label>
          </div>
        </div>
        <DrawerFooter class="flex-row justify-end">
          <Button variant="outline" @click="open = false">{{ t("cancel") }}</Button>
          <Button @click="confirm">{{ t("save") }}</Button>
        </DrawerFooter>
      </div>
    </DrawerContent>
  </Drawer>
</template>
