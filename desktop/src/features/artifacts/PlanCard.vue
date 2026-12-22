<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiProgress from '../../ui/UiProgress.vue'
import { DEFAULT_JITTER, sketchRect } from '../../ui/sketch/sketchPath'
import { COLUMN_LABEL, type BacklogItem, type BacklogState } from '../backlog/backlogTypes'
import type { ParsedProposal } from '../backlog/planProposal'
import { CARD_CLASSES, CARD_FOOTER_CLASSES, SUMMARY_LINES_CLASSES, WRAP_CLASSES, sheetTilt } from './artifactCardClasses'
import { plainSummary } from './artifactsCopy'
import { isStageDone, planChip, planProgressOrCriteria } from './planProgress'

const TAB_WIDTH = 44
const TAB_HEIGHT = 18
const TAB_SEED = 9
const TAB_PATH = sketchRect(TAB_WIDTH, TAB_HEIGHT, TAB_SEED, DEFAULT_JITTER)
const TAB_CLASSES = 'absolute -top-2.5 left-4 flex items-center justify-center bg-surface font-hand text-annotation leading-none text-muted'

const props = defineProps<{
  item: BacklogItem
  proposal: ParsedProposal
  state: BacklogState
  stages: BacklogItem[]
  criteriaProgress?: { done: number; total: number }
}>()

defineEmits<{ open: [] }>()

const { t } = useI18n()

const progress = computed(() => planProgressOrCriteria(props.stages, props.criteriaProgress, props.item.criteria))
const progressLabel = computed(() => {
  if (!progress.value) return ''
  const key = progress.value.kind === 'stages' ? 'artifacts.plan.stagesDone' : 'artifacts.plan.criteriaDone'
  return t(key, { done: progress.value.done, total: progress.value.total })
})
const stageCount = computed(() => (props.stages.length > 0 ? props.stages.length : props.proposal.lots.length))
const stageLabel = computed(() => t('artifacts.plan.stageCount', { count: stageCount.value }, stageCount.value))
const chip = computed(() => planChip(props.state, props.item.column))
const summary = computed(() => plainSummary(props.proposal.summary))
const finished = computed(() => isStageDone(props.item))
// Depois de aceito ou concluído o selo já diz a coluna; antes, o rodapé diz onde o card está.
const cardColumn = computed(() =>
  props.state === 'vinculado' || props.item.column === 'Done' || props.item.column === undefined ? undefined : COLUMN_LABEL[props.item.column],
)
</script>

<template>
  <button type="button" :class="CARD_CLASSES" :style="sheetTilt(item.id)" :aria-label="t('artifacts.plan.openAria', { title: item.title })" @click="$emit('open')">
    <!-- O plano se distingue pela aba desenhada à mão, não pela cor do fundo. -->
    <span aria-hidden="true" :class="TAB_CLASSES" :style="{ width: `${TAB_WIDTH}px`, height: `${TAB_HEIGHT}px` }">
      <svg class="absolute inset-0 overflow-visible text-graphite" :viewBox="`0 0 ${TAB_WIDTH} ${TAB_HEIGHT}`" fill="none" stroke="currentColor">
        <path :d="TAB_PATH" stroke-width="1.2" stroke-linecap="round" vector-effect="non-scaling-stroke" />
      </svg>
      {{ t('artifacts.plan.tabLabel') }}
    </span>
    <span class="flex min-w-0 flex-wrap items-center gap-2 pt-0.5">
      <span :class="['min-w-0 flex-1 text-control font-semibold', finished ? 'text-muted' : 'text-ink', WRAP_CLASSES]">{{ item.title }}</span>
      <UiBadge :status="chip.status" :label="chip.label" />
    </span>
    <span v-if="summary" :class="['text-tiny leading-snug text-muted', SUMMARY_LINES_CLASSES, WRAP_CLASSES]">{{ summary }}</span>
    <span :class="CARD_FOOTER_CLASSES">
      <span v-if="progress" class="flex flex-wrap justify-between gap-x-3">
        <span>{{ progressLabel }}</span>
        <span>{{ progress.percent }}%</span>
      </span>
      <UiProgress v-if="progress" :value="progress.percent" pencil />
      <span class="flex flex-wrap justify-between gap-x-3">
        <span class="font-mono text-faint">{{ item.id }}</span>
        <span v-if="cardColumn">{{ cardColumn }}</span>
        <span v-else-if="(!progress || progress.kind !== 'stages') && stageCount > 0">{{ stageLabel }}</span>
      </span>
    </span>
  </button>
</template>
