<script setup lang="ts">
import { Coffee } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { AWAKE_PRESET_MINUTES, useAwake, type AwakeMode } from '../../features/awake/useAwake'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { MENU_DIVIDER_CLASSES, MENU_HEADING_CLASSES, MENU_PANEL_CLASSES, TOOL_ACTIVE_CLASSES, TOOL_BUTTON_CLASSES, TOOL_IDLE_CLASSES } from './topBarClasses'
import TopBarMenuItem from './TopBarMenuItem.vue'
import { useTopBarPopover } from './useTopBarPopover'

const MINUTES_PER_HOUR = 60
const MIN_CUSTOM_MINUTES = 1
const MAX_CUSTOM_MINUTES = 1440
const FIXED_MODES: readonly Exclude<AwakeMode, 'timed'>[] = ['off', 'tasks', 'full']
const PRESET_CLASSES = `cursor-pointer rounded-sm border px-1.5 py-1 font-mono text-tiny transition-colors ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const awake = useAwake()
const menu = useTopBarPopover()
const customMinutes = ref(String(awake.timedMinutes))
const triggerState = computed(() => {
  if (awake.isAsserting) return 'bg-warn-soft text-warn-text'
  return awake.mode === 'tasks' || menu.open.value ? TOOL_ACTIVE_CLASSES : TOOL_IDLE_CLASSES
})

function presetLabel(minutes: number): string {
  return minutes >= MINUTES_PER_HOUR ? `${minutes / MINUTES_PER_HOUR}h` : `${minutes}m`
}

function choose(mode: AwakeMode, minutes?: number): void {
  awake.setMode(mode, minutes)
  if (typeof minutes === 'number') customMinutes.value = String(minutes)
  menu.open.value = false
}

function applyCustomMinutes(): void {
  const parsed = Number.parseInt(customMinutes.value, 10)
  if (Number.isFinite(parsed) && parsed >= MIN_CUSTOM_MINUTES) choose('timed', parsed)
}
</script>

<template>
  <div :ref="menu.root" class="relative" @keydown.esc="menu.onEscape">
    <UiTooltip :text="t('awake.tooltip')">
      <button
        :ref="menu.trigger"
        type="button"
        data-testid="topbar-awake-button"
        :aria-expanded="menu.open.value"
        :aria-label="t('awake.aria')"
        :class="[TOOL_BUTTON_CLASSES, triggerState]"
        @click="menu.toggle"
      >
        <UiIcon :icon="Coffee" :size="14" />
        <span v-if="awake.remainingLabel" class="font-mono text-[10px] tabular-nums">{{ awake.remainingLabel }}</span>
        <span v-else-if="awake.isAsserting" class="size-1.5 rounded-full bg-warn" aria-hidden="true" />
      </button>
    </UiTooltip>
    <div v-if="menu.open.value" role="menu" data-testid="topbar-awake-menu" :class="[MENU_PANEL_CLASSES, 'right-0 w-64']">
      <div class="flex items-center justify-between px-2 pt-1 pb-1.5">
        <span class="text-tiny font-semibold uppercase tracking-wide text-faint">{{ t('awake.title') }}</span>
        <span v-if="awake.isAsserting" class="text-tiny font-medium text-warn-text">{{ awake.remainingLabel || t('awake.activeBadge') }}</span>
      </div>
      <TopBarMenuItem v-for="mode in FIXED_MODES" :key="mode" :active="awake.mode === mode" class="justify-between" @select="choose(mode)">
        <div class="min-w-0">
          <div class="truncate">{{ t(`awake.modes.${mode}`) }}</div>
          <div class="truncate text-tiny text-faint">{{ t(`awake.modes.${mode}Hint`) }}</div>
        </div>
      </TopBarMenuItem>
      <div :class="MENU_DIVIDER_CLASSES" aria-hidden="true" />
      <p :class="MENU_HEADING_CLASSES">{{ t('awake.timedHeading') }}</p>
      <div class="grid grid-cols-4 gap-1 px-1.5 pb-1">
        <button
          v-for="minutes in AWAKE_PRESET_MINUTES"
          :key="minutes"
          type="button"
          :class="[
            PRESET_CLASSES,
            awake.mode === 'timed' && awake.timedMinutes === minutes
              ? 'border-accent bg-accent-soft font-semibold text-ink'
              : 'border-line bg-surface-2 text-muted hover:bg-hover hover:text-ink',
          ]"
          @click="choose('timed', minutes)"
        >
          {{ presetLabel(minutes) }}
        </button>
      </div>
      <div class="flex items-center gap-1.5 px-1.5 pb-1">
        <input
          v-model="customMinutes"
          type="number"
          :min="MIN_CUSTOM_MINUTES"
          :max="MAX_CUSTOM_MINUTES"
          :aria-label="t('awake.customMinutesAria')"
          class="min-w-0 flex-1 rounded-sm border border-line bg-surface-2 px-2 py-1 font-mono text-tiny text-ink outline-none focus:border-accent"
          @keydown.enter="applyCustomMinutes"
        />
        <span class="text-tiny text-faint">{{ t('awake.minutesUnit') }}</span>
        <button
          type="button"
          class="cursor-pointer rounded-sm border border-line bg-surface-2 px-2 py-1 text-tiny font-medium text-ink hover:bg-hover"
          @click="applyCustomMinutes"
        >
          {{ t('awake.startTimer') }}
        </button>
      </div>
    </div>
  </div>
</template>
