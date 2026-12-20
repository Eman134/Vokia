<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSegmented from '../../../ui/UiSegmented.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import { useAppPreferences, type ActionBarMode } from '../useAppPreferences'
import { INPUT_CLASSES } from './settingRowClasses'

export type ActionBarControlKind = 'actionbar-mode' | 'actionbar-show-flame' | 'actionbar-show-steps' | 'balloon-duration' | 'prototype-assemble'

const MIN_BALLOON_SECONDS = 3
const MAX_BALLOON_SECONDS = 60
const SECONDS_UNIT = 's'

defineProps<{ kind: ActionBarControlKind; label: string }>()

const { t } = useI18n()
const prefs = useAppPreferences()
const barModeOptions = computed((): readonly { label: string; value: ActionBarMode }[] => [
  { label: t('settings.sections.actionBar.barModeAuto'), value: 'auto' },
  { label: t('settings.sections.actionBar.barModeAlwaysOpen'), value: 'always-open' },
])

onMounted(() => {
  if (!prefs.loaded) void prefs.load()
})
</script>

<template>
  <UiSegmented
    v-if="kind === 'actionbar-mode'"
    :options="barModeOptions"
    :model-value="prefs.actionBarMode"
    :label="label"
    @update:model-value="void prefs.setActionBarMode($event as ActionBarMode)"
  />
  <UiSwitch v-else-if="kind === 'actionbar-show-flame'" :model-value="prefs.actionBarShowFlame" :label="label" @update:model-value="void prefs.setActionBarShowFlame($event)" />
  <UiSwitch v-else-if="kind === 'actionbar-show-steps'" :model-value="prefs.actionBarShowSteps" :label="label" @update:model-value="void prefs.setActionBarShowSteps($event)" />
  <UiSwitch v-else-if="kind === 'prototype-assemble'" :model-value="prefs.prototypeAssembleAnimation" :label="label" @update:model-value="void prefs.setPrototypeAssembleAnimation($event)" />
  <div v-else class="flex items-center gap-2">
    <input
      type="number"
      :min="MIN_BALLOON_SECONDS"
      :max="MAX_BALLOON_SECONDS"
      :value="prefs.balloonDurationSec"
      :aria-label="label"
      :class="INPUT_CLASSES"
      @change="void prefs.setBalloonDurationSec(Number(($event.target as HTMLInputElement).value))"
    />
    <span class="text-caption text-muted">{{ SECONDS_UNIT }}</span>
  </div>
</template>
