<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import UiStateGlyph from '../../../ui/UiStateGlyph.vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import ProviderIcon from '../ProviderIcon.vue'
import type { ProviderRailItem } from '../providerModelCatalog'
import { QUOTA_BAR_CLASSES, STATUS_GLYPH, STATUS_TEXT_CLASSES } from './modelPickerStyle'

const FULL_PERCENT = 100

defineProps<{ items: readonly ProviderRailItem[]; selectedId: string | null }>()
const emit = defineEmits<{ select: [providerId: string] }>()

const { t } = useI18n()
</script>

<template>
  <aside
    data-testid="provider-rail"
    role="tablist"
    aria-orientation="vertical"
    :aria-label="t('providers.picker.providersAria')"
    class="flex w-48 shrink-0 flex-col gap-1 overflow-y-auto border-r border-line bg-surface-2/50 p-2 sm:w-52"
  >
    <button
      v-for="rail in items"
      :key="rail.id"
      type="button"
      role="tab"
      :data-testid="`provider-rail-item-${rail.id}`"
      :aria-selected="selectedId === rail.id"
      :class="[
        `flex w-full cursor-pointer flex-col gap-1.5 rounded-md border px-2.5 py-2 text-left transition-colors ${INK_FOCUS_CLASSES}`,
        selectedId === rail.id ? [SELECTED_ROW_CLASSES, 'border-transparent'] : 'border-transparent text-muted hover:bg-surface-2 hover:text-ink',
      ]"
      @click="emit('select', rail.id)"
    >
      <div class="flex items-center gap-2">
        <span
          class="inline-flex size-6 shrink-0 items-center justify-center rounded-sm bg-surface-2 text-ink"
          aria-hidden="true"
        >
          <ProviderIcon :provider-id="rail.id" :label="rail.label" :size="15" />
        </span>
        <div class="flex min-w-0 flex-1 flex-col">
          <span class="flex items-center gap-1.5">
            <span class="truncate text-caption font-semibold">{{ rail.label }}</span>
            <span v-if="rail.isActive" class="size-1.5 shrink-0 rounded-full bg-accent" :title="t('providers.picker.selectedProviderTitle')" aria-hidden="true" />
          </span>
          <span class="flex items-center gap-1 text-tiny" :class="STATUS_TEXT_CLASSES[rail.status]">
            <UiStateGlyph
              v-if="STATUS_GLYPH[rail.status]"
              :state="STATUS_GLYPH[rail.status]!.state"
              :tone="STATUS_GLYPH[rail.status]!.tone"
              :still="STATUS_GLYPH[rail.status]!.still"
              :size="13"
            />
            <span v-else class="size-1.5 shrink-0 rounded-full bg-ok" aria-hidden="true" />
            <span class="truncate">{{ rail.statusLabel }}</span>
          </span>
        </div>
      </div>

      <!-- Sem snapshot de uso o provedor simplesmente não mostra a mini-barra de cota. -->
      <div v-if="rail.quota" :data-testid="`provider-rail-quota-${rail.id}`" class="flex flex-col gap-0.5 pl-8">
        <div class="flex items-center justify-between gap-1 text-tiny">
          <span v-if="rail.quota.usingCredits" class="font-medium text-accent">{{ t('providers.usingCredits') }}</span>
          <span v-else-if="rail.quota.limitedUntilLabel" class="truncate font-medium text-danger">{{ rail.quota.limitedUntilLabel }}</span>
          <span v-else class="text-muted">{{ t('providers.picker.usedQuota') }}</span>
          <span v-if="!rail.quota.usingCredits" class="shrink-0 font-mono tabular-nums text-muted">{{ rail.quota.usedPercent }}%</span>
        </div>
        <div class="h-1 w-full overflow-hidden rounded-full bg-surface-2">
          <div
            class="h-full rounded-full transition-[width] duration-150 ease-out motion-reduce:transition-none"
            :class="QUOTA_BAR_CLASSES[rail.quota.tone]"
            :style="{ width: `${rail.quota.usingCredits ? FULL_PERCENT : rail.quota.usedPercent}%` }"
          />
        </div>
      </div>
      <UiSelectionMark v-if="selectedId === rail.id" />
    </button>
  </aside>
</template>
