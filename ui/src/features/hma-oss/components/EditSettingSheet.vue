<script setup lang="ts">
import { useQuery } from "@tanstack/vue-query"
import { computed, ref, watch } from "vue"

import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"

import { hmaOssApi, type HmaReplacement } from "../api"
import { useHmaI18n } from "../i18n"

const props = defineProps<{ item: HmaReplacement | null }>()
const open = defineModel<boolean>("open", { required: true })
const emit = defineEmits<{ save: [item: HmaReplacement] }>()
const { t } = useHmaI18n()

const databases = ["global", "secure", "system"] as const
const database = ref<string>("global")
const name = ref("")
const value = ref("")
const valueNull = ref(false)
const connectToHook = ref(false)

watch(
  () => open.value,
  (isOpen) => {
    if (!isOpen) return
    database.value = props.item?.database ?? "global"
    name.value = props.item?.name ?? ""
    valueNull.value = props.item ? props.item.value === null : false
    value.value = props.item?.value ?? ""
    connectToHook.value = props.item?.connect_to_hook ?? false
  },
  { immediate: true },
)

const keys = useQuery({
  queryKey: computed(() => ["hma-oss", "settings-keys", database.value] as const),
  queryFn: () => hmaOssApi.settingsKeys(database.value),
  enabled: computed(() => open.value),
  shallow: true,
})

function save() {
  const trimmed = name.value.trim()
  if (!trimmed) return
  emit("save", {
    name: trimmed,
    value: valueNull.value ? null : value.value,
    database: database.value,
    connect_to_hook: connectToHook.value,
  })
  open.value = false
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent>
      <DialogHeader>
        <DialogTitle>{{ t("editSetting") }}</DialogTitle>
      </DialogHeader>
      <div class="flex flex-col gap-4">
        <div class="flex flex-col gap-2">
          <Label>{{ t("settingDatabase") }}</Label>
          <Select v-model="database">
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem v-for="db in databases" :key="db" :value="db">
                {{ t(`database.${db}`) }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="flex flex-col gap-2">
          <Label for="hma-setting-name">{{ t("settingName") }}</Label>
          <Input id="hma-setting-name" v-model="name" list="hma-settings-keys" autocomplete="off" />
          <datalist id="hma-settings-keys">
            <option v-for="key in keys.data.value?.keys ?? []" :key="key" :value="key" />
          </datalist>
        </div>
        <div class="flex items-end gap-3">
          <div class="flex min-w-0 flex-1 flex-col gap-2">
            <Label for="hma-setting-value">{{ t("settingValue") }}</Label>
            <Input
              id="hma-setting-value"
              v-model="value"
              :disabled="valueNull"
              autocomplete="off"
            />
          </div>
          <label class="flex items-center gap-2 pb-2 text-sm">
            <Checkbox v-model="valueNull" />
            {{ t("settingValueNull") }}
          </label>
        </div>
        <div class="flex items-center justify-between gap-3">
          <Label for="hma-setting-hook">{{ t("settingConnectToHook") }}</Label>
          <Switch id="hma-setting-hook" v-model="connectToHook" />
        </div>
      </div>
      <DialogFooter>
        <Button variant="outline" @click="open = false">{{ t("cancel") }}</Button>
        <Button :disabled="!name.trim()" @click="save">{{ t("save") }}</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
