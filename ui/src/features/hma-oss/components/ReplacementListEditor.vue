<script setup lang="ts">
import { Pencil, Plus, Trash2 } from "@lucide/vue"
import { useQuery } from "@tanstack/vue-query"
import { computed, ref, watch } from "vue"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer"

import { hmaOssApi, type HmaReplacement } from "../api"
import { useHmaI18n } from "../i18n"
import EditSettingSheet from "./EditSettingSheet.vue"

const props = defineProps<{ items: readonly HmaReplacement[] }>()
const open = defineModel<boolean>("open", { required: true })
const emit = defineEmits<{ save: [items: HmaReplacement[]] }>()
const { t, dynamic } = useHmaI18n()

const list = ref<HmaReplacement[]>([])
const editing = ref<HmaReplacement | null>(null)
const editOpen = ref(false)
const pickImOpen = ref(false)

watch(
  () => open.value,
  (isOpen) => {
    if (isOpen) list.value = JSON.parse(JSON.stringify(props.items)) as HmaReplacement[]
  },
  { immediate: true },
)

const inputMethods = useQuery({
  queryKey: ["hma-oss", "input-methods"] as const,
  queryFn: hmaOssApi.inputMethods,
  enabled: computed(() => open.value),
  shallow: true,
})

function upsert(item: HmaReplacement) {
  const index = list.value.findIndex(
    (entry) => entry.name === item.name && entry.database === item.database,
  )
  if (index >= 0) list.value[index] = item
  else list.value.push(item)
}

function addCustom() {
  editing.value = null
  editOpen.value = true
}

function addRandomAndroidId() {
  const bytes = crypto.getRandomValues(new Uint8Array(8))
  const hex = [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("")
  upsert({ name: "android_id", value: hex, database: "secure", connect_to_hook: false })
}

function addInputMethod(component: string) {
  upsert({
    name: "default_input_method",
    value: component,
    database: "secure",
    connect_to_hook: false,
  })
  pickImOpen.value = false
}

function editItem(item: HmaReplacement) {
  editing.value = item
  editOpen.value = true
}

function removeItem(item: HmaReplacement) {
  list.value = list.value.filter(
    (entry) => !(entry.name === item.name && entry.database === item.database),
  )
}

function save() {
  emit("save", list.value)
  open.value = false
}
</script>

<template>
  <Drawer v-model:open="open">
    <DrawerContent>
      <div class="mx-auto flex min-h-0 w-full max-w-lg flex-col">
        <DrawerHeader>
          <DrawerTitle>{{ t("extraSettings") }}</DrawerTitle>
        </DrawerHeader>
        <div class="flex min-h-0 flex-col gap-2 overflow-y-auto px-4 pb-2">
          <div
            v-for="item in list"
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
            <Button size="icon-sm" variant="ghost" @click="editItem(item)">
              <Pencil />
            </Button>
            <Button size="icon-sm" variant="ghost" @click="removeItem(item)">
              <Trash2 />
            </Button>
          </div>
          <div class="flex flex-wrap gap-2 pt-1">
            <Button variant="outline" size="sm" @click="addCustom">
              <Plus /> {{ t("addCustomSetting") }}
            </Button>
            <Button variant="outline" size="sm" @click="addRandomAndroidId">
              <Plus /> {{ t("addRandomAndroidId") }}
            </Button>
            <Button
              v-if="(inputMethods.data.value?.methods ?? []).length"
              variant="outline"
              size="sm"
              @click="pickImOpen = true"
            >
              <Plus /> {{ t("addInputMethod") }}
            </Button>
          </div>
        </div>
        <DrawerFooter class="flex-row justify-end">
          <Button variant="outline" @click="open = false">{{ t("cancel") }}</Button>
          <Button @click="save">{{ t("save") }}</Button>
        </DrawerFooter>
      </div>
    </DrawerContent>
  </Drawer>

  <EditSettingSheet v-model:open="editOpen" :item="editing" @save="upsert($event)" />

  <Drawer v-model:open="pickImOpen">
    <DrawerContent>
      <div class="mx-auto flex min-h-0 w-full max-w-lg flex-col">
        <DrawerHeader>
          <DrawerTitle>{{ t("addInputMethod") }}</DrawerTitle>
        </DrawerHeader>
        <div class="flex min-h-0 flex-col gap-1 overflow-y-auto px-4 pb-4">
          <button
            v-for="method in inputMethods.data.value?.methods ?? []"
            :key="method"
            type="button"
            class="state-layer hover:bg-accent cursor-pointer rounded-lg px-3 py-2.5 text-start font-mono text-xs break-all"
            @click="addInputMethod(method)"
          >
            {{ method }}
          </button>
        </div>
      </div>
    </DrawerContent>
  </Drawer>
</template>
