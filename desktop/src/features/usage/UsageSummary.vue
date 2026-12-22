<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { usePopoverMenu } from '../../ui/usePopoverMenu'
import type { ProviderPlanUsage, ProviderUsageWindow } from '../team/events'
import ProviderUsageRing from './ProviderUsageRing.vue'
import { useEconomy } from './useEconomy'
import { useUsage } from './useUsage'
import UsagePanel from './UsagePanel.vue'
import { TONE_TEXT, mostRestrictiveWindow, toneOf } from './usagePlans'

const usage = useUsage()
const economy = useEconomy()
const { t } = useI18n()
const panelId = useId()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const panel = usePopoverMenu(root, trigger)

const ringLabel = computed(() => (economy.economic ? `${usage.ariaLabel} · ${t('economy.badgeTitle')}` : usage.ariaLabel))

function windowsOf(provider: ProviderPlanUsage): ProviderUsageWindow[] {
  const planWindows = [provider.primary, provider.secondary].filter((window): window is ProviderUsageWindow => Boolean(window))
  const fallback = planWindows.length > 0 ? null : mostRestrictiveWindow(provider, usage.now)
  return fallback ? [fallback] : planWindows
}

const readings = computed(() => usage.providerList.map((provider) => ({ provider, windows: windowsOf(provider) })))

watch(
  () => usage.openable,
  (openable) => {
    if (!openable) panel.open.value = false
  },
)

function toggle(): void {
  panel.toggle()
  if (panel.open.value) usage.refreshClock()
}
</script>

<template>
  <div ref="root" class="min-w-0" @keydown.esc="panel.onEscape">
    <button
      ref="trigger"
      type="button"
      data-testid="provider-limits-trigger"
      :class="['flex min-w-0 cursor-pointer flex-wrap items-center justify-end gap-0.5 rounded-md py-0.75 pr-1 pl-0.5 transition-colors enabled:hover:bg-hover disabled:cursor-not-allowed', panel.open.value && 'bg-hover', INK_FOCUS_CLASSES]"
      :disabled="!usage.openable"
      :aria-label="ringLabel"
      :title="ringLabel"
      aria-haspopup="dialog"
      :aria-expanded="panel.open.value"
      :aria-controls="panel.open.value ? panelId : undefined"
      @click="toggle"
    >
      <template v-if="usage.visible">
        <ProviderUsageRing
          v-for="reading in readings"
          :key="reading.provider.providerId"
          :provider="reading.provider"
          :windows="reading.windows"
          :thresholds="usage.thresholdsOf(reading.provider.providerId)"
        />
        <span v-if="usage.mostCritical" class="text-tiny tabular-nums" :class="TONE_TEXT[toneOf(usage.mostCritical.window.percent, usage.mostCritical.thresholds)]">
          {{ usage.mostCritical.window.percent }}%
        </span>
      </template>
      <span v-else class="truncate text-tiny text-muted">{{ t('usage.panel.title') }}</span>
    </button>
    <UsagePanel v-if="panel.open.value" :panel-id="panelId" class="bottom-full left-2 mb-1" @close="panel.close" />
  </div>
</template>
