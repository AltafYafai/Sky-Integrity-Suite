<script setup lang="ts">
import { computed, ref, watch } from "vue"

import { Badge } from "@/components/ui/badge"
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
import { Field, FieldContent, FieldLabel } from "@/components/ui/field"
import { Label } from "@/components/ui/label"
import { Switch } from "@/components/ui/switch"
import { Textarea } from "@/components/ui/textarea"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"

import type { HmaAppPatch, HmaConfig } from "../api"
import { useHmaI18n } from "../i18n"

const props = defineProps<{
  packageName: string
  label: string
  config: HmaConfig
}>()
const open = defineModel<boolean>("open", { required: true })
const emit = defineEmits<{
  save: [patch: HmaAppPatch]
  remove: []
}>()
const { t } = useHmaI18n()
const confirmRemove = ref(false)

const existing = computed(() => props.config.scope[props.packageName])
const patch = ref<HmaAppPatch>({})
const extraList = ref("")
const extraOpposite = ref("")

watch(
  () => open.value && props.packageName,
  (name) => {
    if (!name) return
    const app = existing.value
    patch.value = app
      ? {
          use_whitelist: app.use_whitelist,
          exclude_system_apps: app.exclude_system_apps,
          hide_installation_source: app.hide_installation_source,
          hide_system_installation_source: app.hide_system_installation_source,
          exclude_target_installation_source: app.exclude_target_installation_source,
          invert_activity_launch_protection: app.invert_activity_launch_protection,
          exclude_vold_isolation: app.exclude_vold_isolation,
          apply_templates: [...app.apply_templates],
        }
      : {
          use_whitelist: false,
          exclude_system_apps: true,
          hide_installation_source: false,
          hide_system_installation_source: false,
          exclude_target_installation_source: false,
          invert_activity_launch_protection: false,
          exclude_vold_isolation: false,
          apply_templates: [],
        }
    extraList.value = (app?.extra_app_list ?? []).join("\n")
    extraOpposite.value = (app?.extra_opposite_app_list ?? []).join("\n")
  },
  { immediate: true },
)

const switches = computed(
  () =>
    [
      ["use_whitelist", "useWhitelist"],
      ["exclude_system_apps", "excludeSystemApps"],
      ["hide_installation_source", "hideInstallationSource"],
      ["hide_system_installation_source", "hideSystemInstallationSource"],
      ["exclude_target_installation_source", "excludeTargetInstallationSource"],
      ["invert_activity_launch_protection", "invertActivityLaunchProtection"],
      ["exclude_vold_isolation", "excludeVoldIsolation"],
    ] as const,
)

function lines(text: string): string[] {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
}

function toggleTemplate(name: string, checked: boolean | "indeterminate") {
  const current = new Set(patch.value.apply_templates ?? [])
  if (checked === true) current.add(name)
  else current.delete(name)
  patch.value = { ...patch.value, apply_templates: [...current] }
}

function removeConfirmed() {
  emit("remove")
  open.value = false
}

function save() {
  emit("save", {
    ...patch.value,
    extra_app_list: lines(extraList.value),
    extra_opposite_app_list: lines(extraOpposite.value),
  })
  open.value = false
}
</script>

<template>
  <Drawer v-model:open="open">
    <DrawerContent>
      <div class="mx-auto flex min-h-0 w-full max-w-lg flex-col">
        <DrawerHeader>
          <DrawerTitle class="[overflow-wrap:anywhere]">
            {{ label }}
          </DrawerTitle>
          <DrawerDescription class="font-mono [overflow-wrap:anywhere]">
            {{ packageName }}
          </DrawerDescription>
        </DrawerHeader>

        <div class="flex min-h-0 flex-col gap-5 overflow-y-auto px-4 pb-2">
          <Field>
            <FieldContent class="flex-row items-center justify-between">
              <FieldLabel>{{ t("useWhitelist") }}</FieldLabel>
              <Switch
                :model-value="patch.use_whitelist ?? false"
                @update:model-value="patch.use_whitelist = $event"
              />
            </FieldContent>
          </Field>
          <Field v-for="[key, labelKey] in switches.slice(1)" :key="key" orientation="horizontal">
            <FieldContent class="flex-row items-center justify-between">
              <FieldLabel>{{ t(labelKey) }}</FieldLabel>
              <Switch
                :model-value="patch[key] ?? false"
                @update:model-value="patch[key] = $event"
              />
            </FieldContent>
          </Field>

          <div class="flex flex-col gap-2">
            <Label>{{ t("applyTemplates") }}</Label>
            <p v-if="Object.keys(config.templates).length === 0" class="text-sm">
              {{ t("noTemplates") }}
            </p>
            <div v-else class="flex flex-col gap-1.5">
              <label
                v-for="name in Object.keys(config.templates).sort()"
                :key="name"
                class="flex cursor-pointer items-center gap-2.5 text-sm"
              >
                <Checkbox
                  :model-value="patch.apply_templates?.includes(name) ?? false"
                  @update:model-value="toggleTemplate(name, $event)"
                />
                <span class="min-w-0 flex-1 [overflow-wrap:anywhere]">{{ name }}</span>
                <Badge variant="secondary">
                  {{ config.templates[name]?.is_whitelist ? t("whitelist") : t("blacklist") }}
                </Badge>
              </label>
            </div>
          </div>

          <div class="flex flex-col gap-2">
            <Label for="hma-extra">{{ t("extraAppList") }}</Label>
            <Textarea id="hma-extra" v-model="extraList" rows="3" class="font-mono text-xs" />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="hma-extra-opposite">{{ t("extraOppositeAppList") }}</Label>
            <Textarea
              id="hma-extra-opposite"
              v-model="extraOpposite"
              rows="3"
              class="font-mono text-xs"
            />
          </div>
        </div>

        <DrawerFooter class="flex-row flex-wrap justify-between">
          <Button v-if="existing" variant="destructive" @click="confirmRemove = true">
            {{ t("removeRule") }}
          </Button>
          <span v-else />
          <div class="flex gap-2">
            <Button variant="outline" @click="open = false">{{ t("cancel") }}</Button>
            <Button @click="save">{{ t("save") }}</Button>
          </div>
        </DrawerFooter>
      </div>
    </DrawerContent>
  </Drawer>

  <ConfirmDialog
    v-model:open="confirmRemove"
    :title="t('removeRule')"
    :description="t('removeRuleConfirm')"
    :confirm-label="t('removeRule')"
    destructive
    @confirm="removeConfirmed"
  />
</template>
