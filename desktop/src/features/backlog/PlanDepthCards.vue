<script lang="ts">
import { t } from '../../i18n'
import type { PlanDepth, PlanDetailLevel } from './useItemPlan'

export const DEPTH_LABELS: Record<PlanDepth, string> = {
  get rapido() { return t('backlog.plan.depth.basicLabel') },
  get completo() { return t('backlog.plan.depth.fullLabel') },
}

export const DETAIL_LEVEL_LABELS: Record<PlanDetailLevel, string> = {
  get basico() { return t('backlog.plan.depth.detailBasic') },
  get medio() { return t('backlog.plan.depth.detailMedium') },
  get detalhado() { return t('backlog.plan.depth.detailDetailed') },
}
</script>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { HAND_SELECTED_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const { t: $t } = useI18n()
const model = defineModel<PlanDepth>({ required: true })
const emit = defineEmits<{ chosen: [] }>()

const DEPTH_OPTIONS = computed<{ id: PlanDepth; title: string; effect: string }[]>(() => [
  { id: 'rapido', title: $t('backlog.plan.depth.basicTitle'), effect: $t('backlog.plan.depth.basicEffect') },
  { id: 'completo', title: $t('backlog.plan.depth.fullTitle'), effect: $t('backlog.plan.depth.fullEffect') },
])
const CARD_CLASSES = `flex cursor-pointer flex-col gap-1 rounded-md border-[1.5px] border-line p-2.5 text-left hover:bg-surface-2 ${INK_FOCUS_CLASSES}`
const SWITCH_KEYS = ['ArrowDown', 'ArrowRight', 'ArrowUp', 'ArrowLeft']

const list = ref<HTMLElement>()

function choose(depth: PlanDepth): void {
  model.value = depth
  emit('chosen')
}

// Com duas opções, qualquer seta troca para a outra, como num radiogroup nativo.
function move(event: KeyboardEvent): void {
  if (!SWITCH_KEYS.includes(event.key)) return
  event.preventDefault()
  const next = DEPTH_OPTIONS.value.find((option) => option.id !== model.value)
  if (!next) return
  model.value = next.id
  list.value?.querySelector<HTMLElement>(`[data-depth="${next.id}"]`)?.focus()
}
</script>

<template>
  <div ref="list" role="radiogroup" :aria-label="$t('backlog.plan.depth.label')" class="grid grid-cols-1 gap-2 sm:grid-cols-2" @keydown="move">
    <button
      v-for="option in DEPTH_OPTIONS"
      :key="option.id"
      type="button"
      role="radio"
      :data-depth="option.id"
      :aria-checked="model === option.id"
      :tabindex="model === option.id ? 0 : -1"
      :class="[CARD_CLASSES, model === option.id && HAND_SELECTED_CLASSES]"
      @click="choose(option.id)"
    >
      <span class="text-control font-semibold text-ink">{{ option.title }}</span>
      <span class="text-meta text-muted">{{ option.effect }}</span>
    </button>
  </div>
</template>
