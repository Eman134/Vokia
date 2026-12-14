<script setup lang="ts">
import { computed, onBeforeUnmount, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { storeToRefs } from 'pinia'
import type { ProviderPlanUsage, ProviderUsageWindow } from '../team/events'
import { useEconomy } from './useEconomy'
import { useUsage } from './useUsage'
import ProviderAvatar from './ProviderAvatar.vue'
import UsagePanel from './UsagePanel.vue'
import {
  TONE_TEXT,
  isUsingCredits,
  mostRestrictiveWindow,
  providerDisplayName,
  ringDash,
  toneOf,
  usageBgClass,
  usageStrokeClass,
} from './usagePlans'

defineProps<{ expanded: boolean }>()

const RING_BOX = 30
const RING_CENTER = RING_BOX / 2
const RING_RADIUS = 13
const RING_STROKE = 2.2
const PROVIDER_AVATAR_SIZE = 20
const PANEL_GAP = 10
const PANEL_LEFT = 44 + PANEL_GAP

const store = useUsage()
const { t } = useI18n()
const { providerList, mostCritical, visible, ariaLabel, openable, now } = storeToRefs(store)
const economy = useEconomy()
const ringLabel = computed(() =>
  economy.economic ? `${ariaLabel.value} · ${t('economy.badgeTitle')}` : ariaLabel.value,
)
const open = ref(false)
const panelId = useId()
const rootRef = ref<HTMLElement | null>(null)
const triggerRef = ref<HTMLButtonElement | null>(null)

function onDocumentPointerDown(event: PointerEvent): void {
  if (!open.value) return
  const target = event.target as Node | null
  if (target && rootRef.value?.contains(target)) return
  open.value = false
}

watch(open, (isOpen) => {
  if (isOpen) {
    document.addEventListener('pointerdown', onDocumentPointerDown)
  } else {
    document.removeEventListener('pointerdown', onDocumentPointerDown)
  }
})

watch(openable, (isOpenable) => {
  if (!isOpenable) open.value = false
})

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onDocumentPointerDown)
})

function toggle(): void {
  open.value = !open.value
  if (open.value) store.refreshClock()
}

function closeAndRefocus(): void {
  if (!open.value) return
  open.value = false
  triggerRef.value?.focus()
}

function providerRingWindow(provider: ProviderPlanUsage): ProviderUsageWindow | null {
  const primaries = [provider.primary, provider.secondary, provider.tertiary].filter(
    (w): w is ProviderUsageWindow => Boolean(w),
  )
  if (primaries.length > 0) {
    return primaries.reduce((worst, current) => (current.percent > worst.percent ? current : worst))
  }
  return mostRestrictiveWindow(provider, now.value)
}

function providerAlert(provider: ProviderPlanUsage): boolean {
  const worst = providerRingWindow(provider)
  if (!worst) return false
  const thresholds = store.thresholdsOf(provider.providerId)
  return isUsingCredits(provider) || worst.percent >= thresholds.warn
}
</script>

<template>
  <div ref="rootRef" class="relative flex flex-col" @keydown.esc="closeAndRefocus">
    <button
      ref="triggerRef"
      type="button"
      data-testid="provider-limits-trigger"
      :class="[
        'mt-1 flex w-full flex-col gap-1 rounded-md border-0 bg-transparent p-0 text-left',
        openable ? 'cursor-pointer' : 'disabled:cursor-not-allowed',
      ]"
      :disabled="!openable"
      :aria-label="ringLabel"
      :title="ringLabel"
      :aria-expanded="open"
      :aria-controls="open ? panelId : undefined"
      @click="toggle"
    >
      <div
        v-if="visible && providerList.length > 0"
        :class="
          expanded
            ? 'flex w-full items-center justify-between gap-1 rounded-md border border-line/70 bg-surface/70 px-1.5 py-1 transition-colors hover:bg-hover'
            : 'flex w-full flex-col gap-1'
        "
        data-testid="provider-avatars-stacked"
      >
        <div
          v-for="provider in providerList"
          :key="provider.providerId"
          :class="expanded ? 'relative grid size-7 flex-none place-items-center' : 'flex h-8 w-full items-center whitespace-nowrap'"
          :title="`${providerDisplayName(provider)}${providerRingWindow(provider) ? ` · ${providerRingWindow(provider)!.percent}%` : ''}`"
        >
          <span :class="expanded ? 'relative grid size-7 place-items-center' : 'relative grid h-8 w-9.5 flex-none place-items-center'">
            <svg
              v-if="providerRingWindow(provider)"
              class="absolute"
              :width="expanded ? 26 : RING_BOX"
              :height="expanded ? 26 : RING_BOX"
              :viewBox="`0 0 ${RING_BOX} ${RING_BOX}`"
              aria-hidden="true"
            >
              <circle
                :cx="RING_CENTER"
                :cy="RING_CENTER"
                :r="RING_RADIUS"
                fill="none"
                :stroke-width="RING_STROKE"
                class="stroke-line"
              />
              <circle
                :cx="RING_CENTER"
                :cy="RING_CENTER"
                :r="RING_RADIUS"
                fill="none"
                :stroke-width="RING_STROKE"
                stroke-linecap="round"
                :class="
                  usageStrokeClass(
                    providerRingWindow(provider)!.percent,
                    store.thresholdsOf(provider.providerId),
                    isUsingCredits(provider),
                  )
                "
                :stroke-dasharray="ringDash(providerRingWindow(provider)!.percent, RING_RADIUS)"
                :transform="`rotate(-90 ${RING_CENTER} ${RING_CENTER})`"
              />
            </svg>
            <ProviderAvatar
              :provider-id="provider.providerId"
              :label="providerDisplayName(provider)"
              :size="expanded ? 16 : PROVIDER_AVATAR_SIZE"
              class="relative"
            />
            <span
              v-if="providerAlert(provider)"
              class="absolute top-0 right-0 size-1.5 rounded-full shadow-[0_0_0_1.5px_var(--color-surface)]"
              :class="
                usageBgClass(
                  providerRingWindow(provider)!.percent,
                  store.thresholdsOf(provider.providerId),
                  isUsingCredits(provider),
                )
              "
            />
          </span>
        </div>
        <span
          v-if="expanded && mostCritical"
          class="ml-auto pr-0.5 font-mono text-[10px] font-semibold tabular-nums"
          :class="TONE_TEXT[toneOf(mostCritical.window.percent, mostCritical.thresholds)]"
        >
          {{ mostCritical.window.percent }}%
        </span>
      </div>
      <div v-else class="flex h-9 w-full items-center">
        <span
          class="relative grid h-8 w-9.5 flex-none place-items-center"
          aria-hidden="true"
        >
          <span class="grid size-7 place-items-center rounded-full border border-line bg-surface-2 text-muted">
            <svg
              v-if="mostCritical && visible"
              class="absolute inset-0 size-7"
              viewBox="0 0 28 28"
            >
              <circle cx="14" cy="14" r="12" fill="none" stroke-width="2" class="stroke-line" />
            </svg>
            <span class="font-mono text-tiny font-semibold">AI</span>
          </span>
        </span>
        <span v-if="expanded" class="truncate pr-2 text-tiny text-muted">
          {{ t('usage.panel.title') }}
        </span>
      </div>
    </button>
    <UsagePanel
      v-if="open"
      :panel-id="panelId"
      :style="{ left: `${PANEL_LEFT}px` }"
      @close="closeAndRefocus"
    />
  </div>
</template>
