<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiButton from '../../ui/UiButton.vue'
import UiCheckbox from '../../ui/UiCheckbox.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiProgress from '../../ui/UiProgress.vue'
import UiSelect from '../../ui/UiSelect.vue'
import { DEFAULT_JITTER, sketchCheck } from '../../ui/sketch/sketchPath'
import { COLUMN_LABEL, DEFAULT_COLUMN, MOVABLE_COLUMNS, type BacklogColumn, type BacklogItem } from '../backlog/backlogTypes'

const DONE_COLUMN: BacklogColumn = 'Done'
const CHECK_BOX = 16
const CHECK_SEED = 5
const CHECK_PATH = sketchCheck(CHECK_BOX, CHECK_BOX, CHECK_SEED, DEFAULT_JITTER)
const STRIKE_CLASSES = 'pointer-events-none absolute inset-x-0 top-1/2 h-2 -translate-y-1/2 text-muted'
import { useBacklog } from '../backlog/useBacklog'
import { useOpenCard } from './useOpenCard'
import { progressOf, stageChip, stagesOf } from './planProgress'

const WRAP_CLASSES = 'wrap-break-word'
const ROW_CLASSES = 'flex min-w-0 flex-col gap-3 rounded-md border border-line p-3.5'
const EMPTY_PROGRESS = { done: 0, total: 0, percent: 0 }

const props = defineProps<{ stage: BacklogItem; parentTitle?: string }>()
const { t } = useI18n()

const backlog = useBacklog()
const column = computed<BacklogColumn>(() => props.stage.column ?? DEFAULT_COLUMN)
// Uma etapa em execução (In progress, In review) aparece com a coluna atual, que não é destino de moveTo.
const columnOptions = computed(() =>
  (MOVABLE_COLUMNS.includes(column.value) ? MOVABLE_COLUMNS : [column.value, ...MOVABLE_COLUMNS]).map((value) => ({
    value,
    label: COLUMN_LABEL[value],
  })),
)
const criteria = computed(() => props.stage.criteria ?? [])
const chip = computed(() => stageChip(props.stage))
const isDone = computed(() => column.value === DONE_COLUMN)
const children = computed(() => stagesOf(backlog.items, props.stage.id))
const childCriteria = computed(() => children.value.flatMap((child) => child.criteria ?? []))
function moveTo(target: string | undefined): void {
  const next = MOVABLE_COLUMNS.find((candidate) => candidate === target)
  if (next) backlog.moveTo(props.stage.id, next)
}

const openCard = useOpenCard()

const childProgress = computed(
  () =>
    progressOf(childCriteria.value.filter((criterion) => criterion.done).length, childCriteria.value.length) ??
    EMPTY_PROGRESS,
)
</script>

<template>
  <article :class="ROW_CLASSES" :aria-label="t('artifacts.plan.stageAria', { title: stage.title })">
    <header class="flex min-w-0 flex-col items-start gap-2 sm:flex-row sm:gap-2.5">
      <div class="flex min-w-0 flex-1 flex-col gap-0.5">
        <p v-if="parentTitle" class="truncate text-meta text-muted">↳ {{ parentTitle }}</p>
        <span class="font-mono text-caption text-muted">{{ stage.id }}</span>
        <div class="flex min-w-0 items-start gap-1.5">
          <UiIcon v-if="isDone" :path="CHECK_PATH" :size="CHECK_BOX" class="mt-0.5 flex-none text-ink-pen" />
          <h4 :class="['relative min-w-0 text-control font-semibold', WRAP_CLASSES, isDone ? 'text-muted' : 'text-ink']">
            {{ stage.title }}
            <UiHandLine v-if="isDone" variant="strike" :class="STRIKE_CLASSES" />
          </h4>
        </div>
      </div>
      <UiBadge :status="chip.status" :label="chip.label" />
    </header>

    <div class="flex min-w-0 flex-wrap items-center gap-2">
      <UiSelect
        :model-value="column"
        :options="columnOptions"
        :label="t('artifacts.plan.stageColumnLabel')"
        data-testid="stage-column"
        @update:model-value="moveTo"
      />
      <UiButton variant="quiet" size="sm" data-testid="stage-open" @press="openCard(stage.id)">{{ t('artifacts.plan.openCard') }}</UiButton>
    </div>

    <div v-if="childProgress.total > 0" class="flex flex-col gap-1.5">
      <div class="flex flex-wrap justify-between gap-x-3 text-meta text-muted">
        <span>{{ t('artifacts.plan.childCriteriaProgress', { done: childProgress.done, total: childProgress.total }) }}</span>
        <span>{{ childProgress.percent }}%</span>
      </div>
      <UiProgress :value="childProgress.percent" pencil />
    </div>

    <div v-if="criteria.length" class="flex flex-col gap-2">
      <UiCheckbox v-for="criterion in criteria" :key="criterion.id" :checked="criterion.done" @change="backlog.toggleCriterion(stage.id, criterion.id)">
        {{ criterion.text }}
      </UiCheckbox>
    </div>
  </article>
</template>
