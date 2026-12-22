<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ReasoningEffort } from '../../team/teamApi'
import type { CollapsedModelItem } from '../providerModelCatalog'
import EffortSegments from './EffortSegments.vue'

const ROW_CLASSES = 'group flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-2 text-left text-control transition-colors'
const BADGE_CLASSES = 'inline-flex h-4.5 shrink-0 items-center rounded-sm px-1.5 text-tiny'

const props = defineProps<{ item: CollapsedModelItem; inFreeSection: boolean; highlighted: boolean; busy: boolean; effort: ReasoningEffort | null }>()
const emit = defineEmits<{ hover: []; confirm: [effort?: ReasoningEffort] }>()

const { t } = useI18n()
const enabled = computed(() => props.item.selectable && !props.busy)
const stateClasses = computed(() => {
  if (!enabled.value) return 'cursor-not-allowed opacity-45'
  const hover = props.highlighted ? 'bg-surface-2' : 'hover:bg-surface-2'
  return ['cursor-pointer', hover, props.item.isActive ? SELECTED_ROW_CLASSES : 'text-ink']
})
</script>

<template>
  <div
    role="option"
    data-testid="model-selector-option"
    :data-provider-id="item.providerId"
    :data-model-id="item.baseModelId"
    :aria-selected="item.isActive"
    :class="[ROW_CLASSES, stateClasses]"
    @mouseenter="item.selectable && emit('hover')"
    @click="emit('confirm')"
  >
    <div class="flex min-w-0 flex-1 flex-col gap-0.5">
      <div class="flex min-w-0 items-center gap-1.5">
        <span class="truncate font-mono font-medium text-ink" :title="item.baseModelId">{{ item.baseModelId }}</span>
        <span v-if="item.displayName !== item.baseModelId" class="hidden truncate text-tiny text-muted sm:inline">({{ item.displayName }})</span>
        <span v-if="item.isActive" data-testid="model-selected-badge" :class="[BADGE_CLASSES, 'bg-accent-soft font-semibold text-accent']">
          {{ t('providers.card.selected') }}
        </span>
        <span v-if="item.isFree && !inFreeSection" data-testid="model-free-badge" :class="[BADGE_CLASSES, 'bg-ok-soft font-medium text-ok']">
          {{ t('providers.free') }}
        </span>
      </div>
      <div v-if="item.limitBadge" class="flex items-center gap-1.5">
        <span
          data-testid="model-limit-badge"
          class="inline-flex items-center rounded-sm px-1.5 py-0.5 text-tiny font-medium"
          :class="item.limitBadge.kind === 'credits' ? 'bg-accent-soft text-accent' : 'bg-warn-soft text-warn-text'"
        >
          {{ item.limitBadge.label }}
        </span>
      </div>
    </div>
    <div class="flex shrink-0 items-center gap-2">
      <EffortSegments
        v-if="item.supportedEfforts.length > 0"
        data-testid="model-effort-selector"
        role="group"
        :aria-label="t('providers.picker.reasoningEffortAria')"
        :levels="item.supportedEfforts"
        :current="effort"
        :disabled="!enabled"
        @click.stop
        @pick="emit('confirm', $event)"
      />
      <span class="inline-flex size-4 shrink-0 items-center justify-center text-accent" aria-hidden="true">
        <svg v-if="item.isActive" data-testid="model-active-check" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
          <polyline points="20 6 9 17 4 12" />
        </svg>
      </span>
    </div>
    <UiSelectionMark v-if="item.isActive" />
  </div>
</template>
