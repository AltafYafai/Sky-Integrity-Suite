<script setup lang="ts">
import { computed, ref, watch } from "vue"

import { Button } from "@/components/ui/button"
import {
  Drawer,
  DrawerContent,
  DrawerDescription,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"

import type { HmaApp, HmaTemplate } from "../api"
import { useHmaI18n } from "../i18n"
import AppMultiSelect, { type MultiSelectItem } from "./AppMultiSelect.vue"

const props = defineProps<{
  name: string | null
  isWhitelist: boolean
  initial: HmaTemplate | null
  existingNames: readonly string[]
  apps: readonly HmaApp[]
  labels: ReadonlyMap<string, string>
  scopedCandidates: readonly { packageName: string; label: string }[]
  appliedInitial: readonly string[]
}>()
const open = defineModel<boolean>("open", { required: true })
const emit = defineEmits<{
  save: [
    request: {
      old_name: string | null
      name: string
      is_whitelist: boolean
      app_list: string[]
      applied_packages: string[]
    },
  ]
  remove: []
}>()
const { t } = useHmaI18n()
const confirmRemove = ref(false)

const templateName = ref("")
const targetList = ref<string[]>([])
const appliedList = ref<string[]>([])
const picking = ref<"target" | "applied" | null>(null)

watch(
  () => open.value,
  (isOpen) => {
    if (!isOpen) return
    templateName.value = props.name ?? ""
    targetList.value = [...(props.initial?.app_list ?? [])]
    appliedList.value = [...props.appliedInitial]
  },
  { immediate: true },
)

const duplicate = computed(() => {
  const name = templateName.value.trim()
  return name.length > 0 && name !== props.name && props.existingNames.includes(name)
})

const appItems = computed<MultiSelectItem[]>(() =>
  props.apps.map((app) => ({
    id: app.package_name,
    label: props.labels.get(app.package_name) ?? app.package_name,
    sub: app.package_name,
  })),
)
const scopedItems = computed<MultiSelectItem[]>(() =>
  props.scopedCandidates.map((candidate) => ({
    id: candidate.packageName,
    label: candidate.label,
    sub: candidate.packageName,
  })),
)

function removeConfirmed() {
  emit("remove")
  open.value = false
}

function save() {
  const name = templateName.value.trim()
  if (!name || duplicate.value) return
  emit("save", {
    old_name: props.name,
    name,
    is_whitelist: props.isWhitelist,
    app_list: [...targetList.value],
    applied_packages: [...appliedList.value],
  })
  open.value = false
}
</script>

<template>
  <Drawer v-model:open="open">
    <DrawerContent>
      <div class="mx-auto flex min-h-0 w-full max-w-lg flex-col">
        <DrawerHeader>
          <DrawerTitle>{{ props.name ? t("editTemplate") : t("createTemplate") }}</DrawerTitle>
          <DrawerDescription>
            {{ props.isWhitelist ? t("whitelist") : t("blacklist") }}
          </DrawerDescription>
        </DrawerHeader>

        <div class="flex min-h-0 flex-col gap-4 overflow-y-auto px-4 pb-2">
          <div class="flex flex-col gap-2">
            <Label for="hma-template-name">{{ t("templateName") }}</Label>
            <Input
              id="hma-template-name"
              v-model="templateName"
              maxlength="64"
              :aria-invalid="duplicate"
            />
            <p v-if="duplicate" class="text-destructive text-xs">
              {{ t("templateNameExists") }}
            </p>
          </div>
          <Button variant="outline" class="justify-between" @click="picking = 'target'">
            <span>
              {{
                props.isWhitelist
                  ? t("templateAppsVisible", { count: targetList.length })
                  : t("templateAppsInvisible", { count: targetList.length })
              }}
            </span>
          </Button>
          <Button variant="outline" class="justify-between" @click="picking = 'applied'">
            <span>{{ t("templateApplied", { count: appliedList.length }) }}</span>
          </Button>
        </div>

        <DrawerFooter class="flex-row flex-wrap justify-between">
          <Button v-if="props.name" variant="destructive" @click="confirmRemove = true">
            {{ t("deleteTemplate") }}
          </Button>
          <span v-else />
          <div class="flex gap-2">
            <Button variant="outline" @click="open = false">{{ t("cancel") }}</Button>
            <Button :disabled="!templateName.trim() || duplicate" @click="save">
              {{ t("save") }}
            </Button>
          </div>
        </DrawerFooter>
      </div>
    </DrawerContent>
  </Drawer>

  <AppMultiSelect
    :open="picking === 'target'"
    :title="t('selectApps')"
    :items="appItems"
    :checked="targetList"
    @update:checked="targetList = $event"
    @update:open="(value) => (picking = value ? picking : null)"
  />
  <AppMultiSelect
    :open="picking === 'applied'"
    :title="t('templateAppliedApps')"
    :items="scopedItems"
    :checked="appliedList"
    @update:checked="appliedList = $event"
    @update:open="(value) => (picking = value ? picking : null)"
  />

  <ConfirmDialog
    v-if="props.name"
    v-model:open="confirmRemove"
    :title="t('deleteTemplate')"
    :description="t('deleteTemplateConfirm')"
    :confirm-label="t('deleteTemplate')"
    destructive
    @confirm="removeConfirmed"
  />
</template>
