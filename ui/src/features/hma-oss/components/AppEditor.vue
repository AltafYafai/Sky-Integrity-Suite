<script setup lang="ts">
import { useMutation } from "@tanstack/vue-query"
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
import { Field, FieldContent, FieldLabel } from "@/components/ui/field"
import { Switch } from "@/components/ui/switch"
import AppIcon from "@/core/components/AppIcon.vue"
import ConfirmDialog from "@/core/components/ConfirmDialog.vue"
import { notifySuccess } from "@/core/notify"

import {
  DEFAULT_APP_CONFIG,
  hmaOssApi,
  type HmaApp,
  type HmaAppConfig,
  type HmaConfig,
} from "../api"
import { useHmaI18n } from "../i18n"
import { usePresetsQuery } from "../queries"
import AppMultiSelect, { type MultiSelectItem } from "./AppMultiSelect.vue"
import ReplacementListEditor from "./ReplacementListEditor.vue"

const props = defineProps<{
  packageName: string
  label: string
  mode: "single" | "bulk" | "default"
  config: HmaConfig
  initial: HmaAppConfig | null
  initialEnabled: boolean
  apps: readonly HmaApp[]
  labels: ReadonlyMap<string, string>
  globalAltVold: boolean
  globalDisableActivityLaunchProtection: boolean
}>()
const open = defineModel<boolean>("open", { required: true })
const emit = defineEmits<{
  save: [result: { enabled: boolean; config: HmaAppConfig }]
  remove: []
}>()
const { t, dynamic } = useHmaI18n()
const presets = usePresetsQuery()

const enabled = ref(false)
const working = ref<HmaAppConfig>(JSON.parse(JSON.stringify(DEFAULT_APP_CONFIG)) as HmaAppConfig)
const confirmRemove = ref(false)
const replacementsOpen = ref(false)

const GID_PAIRS: readonly { id: string; label: string }[] = [
  { id: "1015", label: "SDCARD_RW_GID" },
  { id: "1023", label: "MEDIA_RW_GID" },
  { id: "1032", label: "PACKAGE_INFO_GID" },
  { id: "1077", label: "EXTERNAL_STORAGE_GID" },
  { id: "1078", label: "EXT_DATA_RW_GID" },
  { id: "1079", label: "EXT_OBB_RW_GID" },
  { id: "3009", label: "APP_ZYGOTE_GID" },
  { id: "3003", label: "INET_GID" },
  { id: "9997", label: "SHARED_USER_GID" },
]

type SheetKind =
  "templates" | "presets" | "settingTemplates" | "settingPresets" | "extra" | "opposite" | "zygote"
const sheet = ref<SheetKind | null>(null)
const sheetChecked = ref<string[]>([])

function openSheet(kind: SheetKind) {
  const source: Record<SheetKind, string[]> = {
    templates: working.value.apply_templates,
    presets: working.value.apply_presets,
    settingTemplates: working.value.apply_setting_templates,
    settingPresets: working.value.apply_settings_presets,
    extra: working.value.extra_app_list,
    opposite: working.value.extra_opposite_app_list,
    zygote: working.value.restricted_zygote_permissions,
  }
  sheetChecked.value = [...source[kind]]
  sheet.value = kind
}

const sheetItems = computed<MultiSelectItem[]>(() => {
  switch (sheet.value) {
    case "templates":
      return Object.entries(props.config.templates)
        .filter(([, template]) => template.is_whitelist === working.value.use_whitelist)
        .map(([name]) => ({ id: name, label: name }))
    case "presets":
      return (presets.data.value?.app_presets ?? []).map((preset) => ({
        id: preset.name,
        label: dynamic(`presets.${preset.name}`, preset.name),
        sub: String(preset.packages.length),
      }))
    case "settingTemplates":
      return Object.keys(props.config.settings_templates).map((name) => ({
        id: name,
        label: name,
      }))
    case "settingPresets":
      return (presets.data.value?.settings_presets ?? []).map((preset) => ({
        id: preset.name,
        label: dynamic(`presets.${preset.name}`, preset.name),
      }))
    case "zygote":
      return GID_PAIRS.map((pair) => ({ id: pair.id, label: pair.label }))
    default:
      return props.apps.map((app) => ({
        id: app.package_name,
        label: props.labels.get(app.package_name) ?? app.package_name,
        sub: app.package_name,
      }))
  }
})

const sheetTitle = computed(() => {
  switch (sheet.value) {
    case "templates":
      return t("applyTemplates")
    case "presets":
      return t("applyPresets")
    case "settingTemplates":
      return t("applySettingTemplates")
    case "settingPresets":
      return t("applySettingsPresets")
    case "zygote":
      return t("restrictZygotePermissions")
    case "opposite":
      return working.value.use_whitelist ? t("extraInvisible") : t("extraVisible")
    default:
      return working.value.use_whitelist ? t("extraVisible") : t("extraInvisible")
  }
})

watch(sheetChecked, (next) => {
  if (!sheet.value) return
  const target: Record<SheetKind, keyof HmaAppConfig> = {
    templates: "apply_templates",
    presets: "apply_presets",
    settingTemplates: "apply_setting_templates",
    settingPresets: "apply_settings_presets",
    extra: "extra_app_list",
    opposite: "extra_opposite_app_list",
    zygote: "restricted_zygote_permissions",
  }
  working.value[target[sheet.value]] = [...next] as never
})

function setMode(whitelist: boolean) {
  if (working.value.use_whitelist === whitelist) return
  // Mirror the manager app: switching work mode clears applied templates
  // and swaps the extra visible/invisible lists.
  working.value = {
    ...working.value,
    use_whitelist: whitelist,
    apply_templates: [],
    extra_app_list: [...working.value.extra_opposite_app_list],
    extra_opposite_app_list: [...working.value.extra_app_list],
  }
}

watch(
  () => open.value && props.packageName,
  (name) => {
    if (!name) return
    enabled.value = props.initialEnabled
    working.value = JSON.parse(JSON.stringify(props.initial ?? DEFAULT_APP_CONFIG)) as HmaAppConfig
  },
  { immediate: true },
)

const launch = useMutation({
  mutationFn: (request: { force_stop: boolean; user: number }) =>
    hmaOssApi.appLaunch({ package: props.packageName, ...request }),
  meta: { errorTitle: () => t("launchFailed") },
  onSuccess: () => notifySuccess(t("launched")),
})

const pickUserFor = ref<boolean | null>(null)
const userOptions = ref<number[]>([])
function launchAsUser(user: number) {
  launch.mutate({ force_stop: pickUserFor.value ?? false, user })
  pickUserFor.value = null
}

async function launchFlow(forceStop: boolean) {
  try {
    const { users } = await hmaOssApi.appUsers(props.packageName)
    if (users.length > 1) {
      userOptions.value = users
      pickUserFor.value = forceStop
      return
    }
    launch.mutate({ force_stop: forceStop, user: users[0] ?? 0 })
  } catch {
    launch.mutate({ force_stop: forceStop, user: 0 })
  }
}

function removeConfirmed() {
  emit("remove")
  open.value = false
}

function save() {
  emit("save", {
    enabled: enabled.value,
    config: JSON.parse(JSON.stringify(working.value)) as HmaAppConfig,
  })
  open.value = false
}

const switchRows = computed(
  () =>
    [
      ["exclude_system_apps", "excludeSystemApps"],
      ["hide_installation_source", "hideInstallationSource"],
      ["hide_system_installation_source", "hideSystemInstallationSource"],
      ["exclude_target_installation_source", "excludeTargetInstallationSource"],
      ["invert_activity_launch_protection", "invertActivityLaunchProtection"],
      ["exclude_vold_isolation", "excludeVoldIsolation"],
    ] as const,
)

function switchDisabled(key: string): boolean {
  if (key === "exclude_system_apps") return !working.value.use_whitelist
  if (key === "hide_system_installation_source" || key === "exclude_target_installation_source")
    return !working.value.hide_installation_source
  if (key === "exclude_vold_isolation") return !props.globalAltVold
  return false
}
</script>

<template>
  <Drawer v-model:open="open">
    <DrawerContent>
      <div class="mx-auto flex min-h-0 w-full max-w-lg flex-col">
        <DrawerHeader>
          <div class="flex items-center gap-3">
            <AppIcon v-if="mode === 'single'" :package-name="packageName" :label="label" />
            <div class="min-w-0 flex-1">
              <DrawerTitle class="truncate">{{ label }}</DrawerTitle>
              <DrawerDescription class="truncate font-mono">
                {{ packageName }}
              </DrawerDescription>
            </div>
            <div class="flex items-center gap-2">
              <span class="text-sm">{{ t("enableHide") }}</span>
              <Switch v-model="enabled" />
            </div>
          </div>
          <div v-if="mode === 'single'" class="flex flex-wrap gap-2 pt-1">
            <Button
              variant="outline"
              size="sm"
              :disabled="launch.isPending.value"
              @click="launchFlow(true)"
            >
              {{ t("forceStopLaunch") }}
            </Button>
            <Button
              variant="outline"
              size="sm"
              :disabled="launch.isPending.value"
              @click="launchFlow(false)"
            >
              {{ t("launch") }}
            </Button>
          </div>
        </DrawerHeader>

        <div
          class="flex min-h-0 flex-col gap-6 overflow-y-auto px-4 pb-2"
          :aria-disabled="!enabled"
          :class="{ 'pointer-events-none opacity-40': !enabled }"
        >
          <section class="flex flex-col gap-3">
            <h3 class="text-sm font-semibold">{{ t("templateConfig") }}</h3>
            <div class="flex items-center justify-between gap-3">
              <span class="text-sm">{{ t("workMode") }}</span>
              <div class="flex gap-1">
                <Button
                  size="sm"
                  :variant="!working.use_whitelist ? 'default' : 'outline'"
                  @click="setMode(false)"
                >
                  {{ t("blacklist") }}
                </Button>
                <Button
                  size="sm"
                  :variant="working.use_whitelist ? 'default' : 'outline'"
                  @click="setMode(true)"
                >
                  {{ t("whitelist") }}
                </Button>
              </div>
            </div>
            <Field>
              <FieldContent class="flex-row items-center justify-between">
                <FieldLabel>{{ t("excludeSystemApps") }}</FieldLabel>
                <Switch
                  :model-value="working.exclude_system_apps"
                  :disabled="switchDisabled('exclude_system_apps')"
                  @update:model-value="working.exclude_system_apps = $event"
                />
              </FieldContent>
            </Field>
            <div class="flex flex-col gap-1">
              <Button variant="outline" class="justify-between" @click="openSheet('templates')">
                <span>{{ t("applyTemplates") }}</span>
                <span class="text-muted-foreground">{{ working.apply_templates.length }}</span>
              </Button>
              <Button variant="outline" class="justify-between" @click="openSheet('presets')">
                <span>{{ t("applyPresets") }}</span>
                <span class="text-muted-foreground">{{ working.apply_presets.length }}</span>
              </Button>
              <Button
                variant="outline"
                class="justify-between"
                @click="openSheet('settingTemplates')"
              >
                <span>{{ t("applySettingTemplates") }}</span>
                <span class="text-muted-foreground">{{
                  working.apply_setting_templates.length
                }}</span>
              </Button>
              <Button
                variant="outline"
                class="justify-between"
                @click="openSheet('settingPresets')"
              >
                <span>{{ t("applySettingsPresets") }}</span>
                <span class="text-muted-foreground">{{
                  working.apply_settings_presets.length
                }}</span>
              </Button>
              <Button variant="outline" class="justify-between" @click="replacementsOpen = true">
                <span>{{ t("extraSettings") }}</span>
                <span class="text-muted-foreground">{{ working.extra_settings.length }}</span>
              </Button>
              <Button variant="outline" class="justify-between" @click="openSheet('extra')">
                <span>
                  {{ working.use_whitelist ? t("extraVisible") : t("extraInvisible") }}
                </span>
                <span class="text-muted-foreground">{{ working.extra_app_list.length }}</span>
              </Button>
              <Button variant="outline" class="justify-between" @click="openSheet('opposite')">
                <span>
                  {{ working.use_whitelist ? t("extraInvisible") : t("extraVisible") }}
                </span>
                <span class="text-muted-foreground">{{
                  working.extra_opposite_app_list.length
                }}</span>
              </Button>
            </div>
          </section>

          <section class="flex flex-col gap-3">
            <h3 class="text-sm font-semibold">{{ t("spoofing") }}</h3>
            <Field
              v-for="[key, labelKey] in switchRows.slice(1, 4)"
              :key="key"
              orientation="horizontal"
            >
              <FieldContent class="flex-row items-center justify-between">
                <FieldLabel>{{ t(labelKey) }}</FieldLabel>
                <Switch
                  :model-value="working[key]"
                  :disabled="switchDisabled(key)"
                  @update:model-value="working[key] = $event"
                />
              </FieldContent>
            </Field>
            <p class="text-muted-foreground text-xs leading-5">
              {{ t("hideInstallationSourceDesc") }}
            </p>
          </section>

          <section class="flex flex-col gap-3">
            <h3 class="text-sm font-semibold">{{ t("preferences") }}</h3>
            <Field orientation="horizontal">
              <FieldContent class="flex-row items-center justify-between">
                <FieldLabel>{{ t("invertActivityLaunchProtection") }}</FieldLabel>
                <Switch
                  :model-value="working.invert_activity_launch_protection"
                  @update:model-value="working.invert_activity_launch_protection = $event"
                />
              </FieldContent>
            </Field>
            <p class="text-muted-foreground text-xs leading-5">
              {{
                t("globalActivityLaunchProtection", {
                  state: globalDisableActivityLaunchProtection ? t("no") : t("yes"),
                })
              }}
            </p>
            <Button variant="outline" class="justify-between" @click="openSheet('zygote')">
              <span>{{ t("restrictZygotePermissions") }}</span>
              <span class="text-muted-foreground">
                {{ working.restricted_zygote_permissions.length }}
              </span>
            </Button>
            <Field orientation="horizontal">
              <FieldContent class="flex-row items-center justify-between">
                <FieldLabel>{{ t("excludeVoldIsolation") }}</FieldLabel>
                <Switch
                  :model-value="working.exclude_vold_isolation"
                  :disabled="switchDisabled('exclude_vold_isolation')"
                  @update:model-value="working.exclude_vold_isolation = $event"
                />
              </FieldContent>
            </Field>
          </section>
        </div>

        <DrawerFooter class="flex-row flex-wrap justify-between">
          <Button
            v-if="mode === 'single' && initial"
            variant="destructive"
            @click="confirmRemove = true"
          >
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

  <AppMultiSelect
    :open="sheet !== null"
    :title="sheetTitle"
    :items="sheetItems"
    :checked="sheetChecked"
    @update:checked="sheetChecked = $event"
    @update:open="(value) => (sheet = value ? sheet : null)"
  />
  <ReplacementListEditor
    v-model:open="replacementsOpen"
    :items="working.extra_settings"
    @save="working.extra_settings = $event"
  />

  <Drawer :open="pickUserFor !== null" @update:open="(v) => (pickUserFor = v ? pickUserFor : null)">
    <DrawerContent>
      <div class="mx-auto flex w-full max-w-lg flex-col px-4 pb-6">
        <DrawerHeader>
          <DrawerTitle>{{ t("selectUser") }}</DrawerTitle>
        </DrawerHeader>
        <div class="flex flex-col gap-1">
          <Button
            v-for="user in userOptions"
            :key="user"
            variant="outline"
            class="justify-start"
            @click="launchAsUser(user)"
          >
            {{ t("userId", { id: user }) }}
          </Button>
        </div>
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
