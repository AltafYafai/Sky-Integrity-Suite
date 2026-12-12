<script setup lang="ts">
import { Search } from "@lucide/vue"
import { computed, ref, watch } from "vue"

import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  Drawer,
  DrawerContent,
  DrawerDescription,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer"
import { Input } from "@/components/ui/input"
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group"
import { Label } from "@/components/ui/label"
import { Switch } from "@/components/ui/switch"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"

import type { HmaApp, HmaTemplate } from "../api"
import { useHmaI18n } from "../i18n"

const props = defineProps<{
  /** Existing template name, or `null` when creating. */
  name: string | null
  initial: HmaTemplate | null
  apps: readonly HmaApp[]
  labels: ReadonlyMap<string, string>
}>()
const open = defineModel<boolean>("open", { required: true })
const emit = defineEmits<{
  save: [name: string, template: HmaTemplate]
  remove: []
}>()
const { t } = useHmaI18n()
const confirmRemove = ref(false)

const templateName = ref("")
const isWhitelist = ref(false)
const selected = ref<Set<string>>(new Set())
const query = ref("")

watch(
  () => open.value && props.name,
  () => {
    templateName.value = props.name ?? ""
    isWhitelist.value = props.initial?.is_whitelist ?? false
    selected.value = new Set(props.initial?.app_list ?? [])
    query.value = ""
  },
  { immediate: true },
)

const visibleApps = computed(() => {
  const needle = query.value.trim().toLowerCase()
  return props.apps
    .filter(
      (app) =>
        !needle ||
        app.package_name.toLowerCase().includes(needle) ||
        (props.labels.get(app.package_name) ?? "").toLowerCase().includes(needle),
    )
    .sort((a, b) => {
      const aSelected = selected.value.has(a.package_name)
      const bSelected = selected.value.has(b.package_name)
      return aSelected === bSelected
        ? a.package_name.localeCompare(b.package_name)
        : aSelected
          ? -1
          : 1
    })
})

// Packages in the template but no longer installed stay listed so they can be kept.
const orphaned = computed(() =>
  [...selected.value].filter((pkg) => !props.apps.some((app) => app.package_name === pkg)),
)

function toggle(pkg: string, checked: boolean | "indeterminate") {
  const next = new Set(selected.value)
  if (checked === true) next.add(pkg)
  else next.delete(pkg)
  selected.value = next
}

function removeConfirmed() {
  emit("remove")
  open.value = false
}

function save() {
  const name = templateName.value.trim()
  if (!name) return
  emit("save", name, {
    is_whitelist: isWhitelist.value,
    app_list: [...selected.value].sort(),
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
          <DrawerDescription>{{ t("templatesHelp") }}</DrawerDescription>
        </DrawerHeader>

        <div class="flex min-h-0 flex-col gap-5 overflow-y-auto px-4 pb-2">
          <div class="flex flex-col gap-2">
            <Label for="hma-template-name">{{ t("templateName") }}</Label>
            <Input
              id="hma-template-name"
              v-model="templateName"
              :disabled="props.name !== null"
              maxlength="64"
            />
          </div>

          <div class="flex items-center justify-between gap-3">
            <Label for="hma-template-mode">{{ t("useWhitelist") }}</Label>
            <Switch id="hma-template-mode" v-model="isWhitelist" />
          </div>

          <div class="flex flex-col gap-2">
            <Label>{{ t("selectApps") }} · {{ selected.size }}</Label>
            <InputGroup>
              <InputGroupAddon><Search /></InputGroupAddon>
              <InputGroupInput
                v-model="query"
                :placeholder="t('searchApps')"
                :aria-label="t('searchApps')"
              />
            </InputGroup>
            <div class="flex max-h-72 flex-col gap-1 overflow-y-auto">
              <label
                v-for="pkg in orphaned"
                :key="pkg"
                class="flex cursor-pointer items-center gap-2.5 py-1 text-sm"
              >
                <Checkbox
                  :model-value="selected.has(pkg)"
                  @update:model-value="toggle(pkg, $event)"
                />
                <span class="min-w-0 flex-1 truncate font-mono text-xs">{{ pkg }}</span>
              </label>
              <label
                v-for="app in visibleApps"
                :key="app.package_name"
                class="flex cursor-pointer items-center gap-2.5 py-1 text-sm"
              >
                <Checkbox
                  :model-value="selected.has(app.package_name)"
                  @update:model-value="toggle(app.package_name, $event)"
                />
                <span class="min-w-0 flex-1 truncate">
                  {{ labels.get(app.package_name) ?? app.package_name }}
                  <span class="text-muted-foreground block truncate font-mono text-xs">
                    {{ app.package_name }}
                  </span>
                </span>
              </label>
            </div>
          </div>
        </div>

        <DrawerFooter class="flex-row flex-wrap justify-between">
          <Button v-if="props.name" variant="destructive" @click="confirmRemove = true">
            {{ t("deleteTemplate") }}
          </Button>
          <span v-else />
          <div class="flex gap-2">
            <Button variant="outline" @click="open = false">{{ t("cancel") }}</Button>
            <Button :disabled="!templateName.trim()" @click="save">{{ t("save") }}</Button>
          </div>
        </DrawerFooter>
      </div>
    </DrawerContent>
  </Drawer>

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
