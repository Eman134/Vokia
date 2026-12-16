<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiSegmented from '../../../ui/UiSegmented.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { PERIOD_OPTIONS } from '../useUsageAnalytics'
import { ALL_VALUE, useAnalyticsFilters } from './useAnalyticsFilters'

const DATE_INPUT_CLASSES = `h-9 rounded-md border border-line bg-surface px-2.5 text-control text-ink transition-colors hover:border-faint ${INK_FOCUS_CLASSES}`
const CHIP_CLASSES = 'inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-1 text-caption transition-colors'
const CHIP_ACTIVE_CLASSES = 'border-ink bg-ink text-bg font-semibold'
const CHIP_IDLE_CLASSES = 'border-line bg-surface text-ink hover:bg-hover'

defineProps<{ loading: boolean }>()

const { t } = useI18n()
const filters = useAnalyticsFilters()
const { period, draftFrom, draftTo, project, provider, agent } = filters
</script>

<template>
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="flex flex-wrap items-center gap-3">
      <UiSegmented v-model="period" :options="PERIOD_OPTIONS" :label="t('usage.analytics.periodAria')" wrap />
      <div v-if="period === 'custom'" class="flex flex-wrap items-center gap-2">
        <label class="flex items-center gap-1.5 text-caption text-muted">
          <span>{{ t('usage.analytics.fromLabel') }}</span>
          <input v-model="draftFrom" type="date" :aria-label="t('usage.analytics.fromAria')" :class="DATE_INPUT_CLASSES" />
        </label>
        <label class="flex items-center gap-1.5 text-caption text-muted">
          <span>{{ t('usage.analytics.toLabel') }}</span>
          <input v-model="draftTo" type="date" :aria-label="t('usage.analytics.toAria')" :class="DATE_INPUT_CLASSES" />
        </label>
        <UiButton variant="primary" size="lg" :disabled="loading || !draftFrom || !draftTo" @press="filters.applyCustomRange">
          {{ t('usage.analytics.apply') }}
        </UiButton>
      </div>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <UiSelect v-model="project" :options="filters.projectOptions.value" :label="t('usage.analytics.filterProjectAria')" class="w-44 max-w-full" />
      <UiSelect v-model="provider" :options="filters.providerOptions.value" :label="t('usage.analytics.filterProviderAria')" class="w-44 max-w-full" />
    </div>
  </div>

  <div
    v-if="filters.agentOptions.value.length > 1"
    class="flex flex-wrap items-center gap-1.5"
    role="group"
    :aria-label="t('usage.analytics.filterAgentAria')"
  >
    <button
      v-for="option in filters.agentOptions.value"
      :key="option.value"
      type="button"
      :class="[CHIP_CLASSES, agent === option.value ? CHIP_ACTIVE_CLASSES : CHIP_IDLE_CLASSES]"
      :aria-pressed="agent === option.value"
      @click="agent = option.value"
    >
      <AgentPortrait v-if="option.value !== ALL_VALUE" :who="option.value" :size="18" />
      <span>{{ option.label }}</span>
    </button>
  </div>
</template>
