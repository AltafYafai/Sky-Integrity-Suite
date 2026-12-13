<script setup lang="ts">
import { computed, ref, watch } from "vue"

import { Button } from "@/components/ui/button"
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"

import type { HmaReplacement } from "../api"
import { useHmaI18n } from "../i18n"
import AppMultiSelect, { type MultiSelectItem } from "./AppMultiSelect.vue"
import ReplacementListEditor from "./ReplacementListEditor.vue"

const props = defineProps<{
  name: string | null
  initial: readonly HmaReplacement[] | null
  existingNames: readonly string[]
  scopedCandidates: readonly { packageName: string; label: string }[]
  appliedInitial: readonly string[]
}>()
const open = defineModel<boolean>("open", { required: true })
const emit = defineEmits<{
  save: [
    request: {
      old_name: string | null
      name: string
      items: HmaReplacement[]
      applied_packages: string[]
    },
  ]
  remove: []
}>()
const { t } = useHmaI18n()
const confirmRemove = ref(false)
const itemsOpen = ref(false)
const appliedOpen = ref(false)

const templateName = ref("")
const items = ref<HmaReplacement[]>([])
const appliedList = ref<string[]>([])

watch(
  () => open.value,
  (isOpen) => {
    if (!isOpen) return
    templateName.value = props.name ?? ""
    items.value = JSON.parse(JSON.stringify(props.initial ?? [])) as HmaReplacement[]
    appliedList.value = [...props.appliedInitial]
  },
  { immediate: true },
)

const duplicate = computed(() => {
  const name = templateName.value.trim()
  return name.length > 0 && name !== props.name && props.existingNames.includes(name)
})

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
    items: [...items.value],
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
          <DrawerTitle>{{
            props.name ? t("editSettingsTemplate") : t("createSettingsTemplate")
          }}</DrawerTitle>
        </DrawerHeader>

        <div class="flex min-h-0 flex-col gap-4 overflow-y-auto px-4 pb-2">
          <div class="flex flex-col gap-2">
            <Label for="hma-settings-template-name">{{ t("templateName") }}</Label>
            <Input
              id="hma-settings-template-name"
              v-model="templateName"
              maxlength="64"
              :aria-invalid="duplicate"
            />
            <p v-if="duplicate" class="text-destructive text-xs">
              {{ t("templateNameExists") }}
            </p>
          </div>
          <Button variant="outline" class="justify-between" @click="itemsOpen = true">
            <span>{{ t("templateSettingCount", { count: items.length }) }}</span>
          </Button>
          <Button variant="outline" class="justify-between" @click="appliedOpen = true">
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

  <ReplacementListEditor v-model:open="itemsOpen" :items="items" @save="items = $event" />
  <AppMultiSelect
    v-model:open="appliedOpen"
    v-model:checked="appliedList"
    :title="t('templateAppliedApps')"
    :items="scopedItems"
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
