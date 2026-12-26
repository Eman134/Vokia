<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import { BarChart3, RefreshCw } from 'lucide-vue-next'
import { useNavigation } from '../../shell/useNavigation'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import type { ProviderPlanUsage, ProviderUsageWindow } from '../team/events'
import ProviderAvatar from './ProviderAvatar.vue'
import { useUsage } from './useUsage'
import {
  TONE_TEXT,
  allWindowsOf,
  clampPercent,
  isUsingCredits,
  mostRestrictiveWindow,
  paceInfo,
  primaryWindowsOf,
  providerDisplayName,
  renewsLabel,
  stateOf,
  updatedLabel,
  usageBgClass,
  windowKindLabel,
} from './usagePlans'

defineProps<{ panelId: string }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()

const PANEL_TITLE = computed(() => t('usage.panel.title'))
const CREDITS_BADGE_LABEL = computed(() => t('usage.panel.creditsBadge'))
const READ_FAILED_LABEL = computed(() => t('usage.panel.readFailed'))
const NO_DATA_BADGE_LABEL = computed(() => t('usage.panel.noDataBadge'))
const UNAVAILABLE_BADGE_LABEL = computed(() => t('usage.panel.unavailableBadge'))
const NO_DATA_TEXT = computed(() => t('usage.panel.noDataText'))
const ABOVE_PACE_LABEL = computed(() => t('usage.panel.abovePace'))
const REFRESH_LABEL = computed(() => t('usage.panel.refresh'))

function hasWindows(provider: ProviderPlanUsage): boolean {
  return allWindowsOf(provider).length > 0
}

const navigation = useNavigation()
const store = useUsage()
const { providerList, latestUpdatedAtMs, now, openable, startupError, refreshing } = storeToRefs(store)

function openAnalytics(): void {
  navigation.goTo('estatisticas')
  emit('close')
}

function providerStatus(provider: ProviderPlanUsage) {
  const worst = mostRestrictiveWindow(provider, now.value)
  const thresholds = store.thresholdsOf(provider.providerId)
  return stateOf(worst?.percent ?? 0, thresholds, isUsingCredits(provider))
}

function windowBarClass(provider: ProviderPlanUsage, window: ProviderUsageWindow): string {
  return usageBgClass(window.percent, store.thresholdsOf(provider.providerId), isUsingCredits(provider))
}

function paceTooltip(window: ProviderUsageWindow): string | undefined {
  const pace = paceInfo(window, now.value)
  if (!pace) return undefined
  const quotaUsed = Math.round(clampPercent(window.percent))
  const timeElapsed = Math.round(pace.expectedUsedPercent)
  return pace.status === 'above-pace'
    ? t('usage.panel.paceAbove', { quotaUsed, timeElapsed })
    : t('usage.panel.paceSustainable', { quotaUsed, timeElapsed })
}

function paceMarkerClass(window: ProviderUsageWindow): string {
  const pace = paceInfo(window, now.value)
  if (!pace) return 'bg-graphite'
  return pace.status === 'above-pace' ? 'bg-danger' : 'bg-ok'
}

function isAbovePace(window: ProviderUsageWindow): boolean {
  return paceInfo(window, now.value)?.status === 'above-pace'
}
</script>

<template>
  <div
    v-if="openable"
    :id="panelId"
    role="dialog"
    :aria-label="PANEL_TITLE"
    class="absolute z-50 flex max-h-[78vh] w-[420px] max-w-[calc(100vw-1rem)] flex-col gap-1.5 overflow-y-auto rounded-md border border-line bg-surface p-2 text-left text-ink shadow-paper"
  >
    <div class="flex items-center justify-between gap-2 border-b border-line pb-1.5">
      <div class="flex min-w-0 items-baseline gap-1.5 leading-none">
        <b class="shrink-0 text-small">{{ PANEL_TITLE }}</b>
        <span v-if="latestUpdatedAtMs !== null" class="truncate text-micro text-muted">{{
          updatedLabel(latestUpdatedAtMs, now)
        }}</span>
      </div>

      <div class="flex shrink-0 items-center gap-1">
        <button
          type="button"
          class="inline-flex h-6 cursor-pointer items-center gap-1 rounded-md border border-line bg-surface-2 px-1.5 text-tiny font-medium text-ink transition-colors hover:border-accent hover:bg-hover"
          :title="t('usage.panel.openAnalytics')"
          @click="openAnalytics"
        >
          <BarChart3 class="size-3 text-muted" aria-hidden="true" />
          <span>{{ t('usage.panel.openAnalytics') }}</span>
        </button>
        <button
          type="button"
          class="grid size-6 cursor-pointer place-items-center rounded-md border border-line bg-surface-2 text-ink transition-colors hover:border-accent hover:bg-hover disabled:cursor-not-allowed disabled:opacity-60"
          :disabled="refreshing"
          :aria-label="REFRESH_LABEL"
          :title="REFRESH_LABEL"
          @click="store.refresh()"
        >
          <RefreshCw class="size-3" :class="refreshing && 'animate-spin'" aria-hidden="true" />
        </button>
        <UiCloseButton class="size-6!" @press="emit('close')" />
      </div>
    </div>

    <template v-if="providerList.length > 0">
      <div
        v-for="provider in providerList"
        :key="provider.providerId"
        class="flex flex-col gap-1 rounded-md border border-line/70 bg-surface-2/40 px-2.5 py-1.5"
      >
        <div class="flex flex-wrap items-center gap-1.5 text-small leading-tight">
          <ProviderAvatar
            :provider-id="provider.providerId"
            :label="providerDisplayName(provider)"
            :size="16"
          />
          <b class="font-semibold">{{ providerDisplayName(provider) }}</b>
          <span
            v-if="provider.creditsAvailable === true"
            class="rounded-sm bg-accent-soft px-1.5 py-0 text-micro leading-4 font-semibold text-accent"
          >
            {{ CREDITS_BADGE_LABEL }}
          </span>
          <span
            v-else-if="hasWindows(provider)"
            class="ml-auto text-tiny font-semibold"
            :class="TONE_TEXT[providerStatus(provider).tone]"
          >
            {{ providerStatus(provider).label }}
          </span>
          <span
            v-else-if="provider.readFailed"
            class="ml-auto text-tiny font-semibold"
            :class="TONE_TEXT.warn"
          >
            {{ UNAVAILABLE_BADGE_LABEL }}
          </span>
          <span
            v-else
            class="ml-auto text-tiny font-semibold"
            :class="TONE_TEXT.muted"
          >
            {{ NO_DATA_BADGE_LABEL }}
          </span>
        </div>

        <span v-if="provider.readFailed" class="text-micro leading-tight text-warn-text">
          {{ READ_FAILED_LABEL }}
        </span>
        <span v-else-if="!hasWindows(provider)" class="text-micro leading-tight text-muted">
          {{ NO_DATA_TEXT }}
        </span>

        <div
          v-for="(window, wIdx) in primaryWindowsOf(provider)"
          :key="`${provider.providerId}-w-${wIdx}`"
          class="flex flex-col gap-0.5"
        >
          <span class="grid grid-cols-[50px_minmax(0,1fr)_32px] items-center gap-1.5 text-tiny leading-none">
            <span class="truncate text-muted">{{ windowKindLabel(window.kind, window.label) }}</span>
            <span
              class="relative h-1.5 rounded-full bg-surface-2"
              :title="paceTooltip(window)"
            >
              <span
                class="block h-full rounded-full"
                :class="windowBarClass(provider, window)"
                :style="{ width: `${clampPercent(window.percent)}%` }"
              />
              <span
                v-if="paceInfo(window, now)"
                class="pointer-events-none absolute -top-0.5 -bottom-0.5 w-0.5 -translate-x-1/2 rounded-full"
                :class="paceMarkerClass(window)"
                :style="{ left: `${paceInfo(window, now)!.expectedUsedPercent}%` }"
                aria-hidden="true"
              />
            </span>
            <span class="text-right font-medium tabular-nums">{{ window.percent }}%</span>
          </span>
          <span class="flex items-center justify-between gap-2 pl-[56px] text-micro leading-tight text-muted">
            <span>{{ renewsLabel(window.resetsAt, now) }}</span>
            <span v-if="isAbovePace(window)" class="font-medium text-warn-text">{{ ABOVE_PACE_LABEL }}</span>
          </span>
        </div>

        <div
          v-if="provider.groups && provider.groups.length > 0"
          class="flex flex-col gap-1 border-t border-line/70 pt-1"
        >
          <div
            v-for="group in provider.groups"
            :key="`${provider.providerId}-g-${group.id}`"
            class="flex flex-col gap-0.5"
          >
            <span class="flex items-baseline justify-between gap-2 leading-tight">
              <span
                class="min-w-0 truncate text-tiny font-medium text-muted"
                :title="group.models?.length ? group.models.join(', ') : group.label"
              >
                {{ group.label }}
              </span>
              <span class="flex shrink-0 items-baseline gap-1.5 text-micro text-muted">
                <span>{{ renewsLabel(group.window.resetsAt, now) }}</span>
                <span v-if="isAbovePace(group.window)" class="font-medium text-warn-text">{{ ABOVE_PACE_LABEL }}</span>
              </span>
            </span>
            <span class="grid grid-cols-[minmax(0,1fr)_32px] items-center gap-1.5 text-tiny leading-none">
              <span
                class="relative h-1.5 rounded-full bg-surface-2"
                :title="paceTooltip(group.window)"
              >
                <span
                  class="block h-full rounded-full"
                  :class="windowBarClass(provider, group.window)"
                  :style="{ width: `${clampPercent(group.window.percent)}%` }"
                />
                <span
                  v-if="paceInfo(group.window, now)"
                  class="pointer-events-none absolute -top-0.5 -bottom-0.5 w-0.5 -translate-x-1/2 rounded-full"
                  :class="paceMarkerClass(group.window)"
                  :style="{ left: `${paceInfo(group.window, now)!.expectedUsedPercent}%` }"
                  aria-hidden="true"
                />
              </span>
              <span class="text-right font-medium tabular-nums">{{ group.window.percent }}%</span>
            </span>
          </div>
        </div>
      </div>
    </template>
    <span v-else class="text-meta" :class="TONE_TEXT.danger">{{ startupError }}</span>
  </div>
</template>
