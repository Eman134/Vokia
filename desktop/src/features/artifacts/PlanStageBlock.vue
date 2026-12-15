<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiButton from '../../ui/UiButton.vue'
import UiCheckbox from '../../ui/UiCheckbox.vue'
import UiEditButton from '../../ui/UiEditButton.vue'
import { useBacklog } from '../backlog/useBacklog'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useRoster } from '../team/useRoster'
import type { PlanStageView } from './planDocument'
import {
  FIELD_LABEL_CLASSES,
  MD_ITEM_CLASSES,
  MD_LIST_CLASSES,
  PLAN_BRIEF_BOX_CLASSES,
  PLAN_FILE_CHIP_CLASSES,
  PLAN_STAGE_CARD_CLASSES,
} from './planClasses'
import PlanRichText from './PlanRichText.vue'
import { useOpenCard } from './useOpenCard'

const PORTRAIT_SIZE = 20

type ListKind = 'task' | 'steps' | 'done' | 'limits'

const LIST_CONTAINER_CLASSES: Record<ListKind, string> = {
  task: 'flex min-w-0 flex-col gap-1.5 text-small text-ink',
  steps: 'flex min-w-0 flex-col gap-1.5 text-small text-ink',
  done: 'flex min-w-0 flex-col gap-1.5 rounded-sm border-l-2 border-ok bg-ok-soft/45 px-3 py-2.5 text-small text-ink',
  limits: 'flex min-w-0 flex-col gap-1.5 rounded-sm border-l-2 border-warn bg-warn-soft/45 px-3 py-2.5 text-small text-ink',
}

const LIST_LABEL_CLASSES: Record<ListKind, string> = {
  task: FIELD_LABEL_CLASSES,
  steps: FIELD_LABEL_CLASSES,
  done: 'font-semibold text-ok',
  limits: 'font-semibold text-warn-text',
}

const LIST_DOT_CLASSES: Record<Exclude<ListKind, 'steps'>, string> = {
  task: 'mt-2 size-1.5 shrink-0 rounded-full bg-graphite',
  done: 'mt-2 size-1.5 shrink-0 rounded-full bg-ok',
  limits: 'mt-2 size-1.5 shrink-0 rounded-full bg-warn',
}

const props = defineProps<{ stage: PlanStageView; editable: boolean }>()
defineEmits<{ edit: [] }>()

const { t } = useI18n()
const backlog = useBacklog()
const roster = useRoster()
const openCard = useOpenCard()

// O quê e Por quê são obrigatórios na delegação: numa etapa do plano, vazios ficam visíveis como pendência.
const briefRows = computed(() =>
  [
    { label: t('artifacts.planStage.what'), value: props.stage.what, required: props.stage.fromPlan },
    { label: t('artifacts.planStage.why'), value: props.stage.why, required: props.stage.fromPlan },
    { label: t('artifacts.planStage.when'), value: props.stage.when, required: false },
  ].filter((row) => row.required || row.value !== ''),
)

const lists = computed(() =>
  (
    [
      { kind: 'task', label: t('artifacts.planStage.task'), values: props.stage.tasks, numbered: false },
      { kind: 'steps', label: t('artifacts.planStage.steps'), values: props.stage.steps, numbered: true },
      { kind: 'done', label: t('artifacts.planStage.done'), values: props.stage.done, numbered: false },
      { kind: 'limits', label: t('artifacts.planStage.limits'), values: props.stage.limits, numbered: false },
    ] as const
  ).filter((list) => list.values.length > 0),
)
const criteria = computed(() => props.stage.card?.criteria ?? [])
</script>

<template>
  <article
    :aria-label="t('artifacts.plan.stageAria', { title: stage.title })"
    data-testid="plan-stage"
    :class="PLAN_STAGE_CARD_CLASSES"
  >
    <header class="flex min-w-0 flex-col gap-2 sm:flex-row sm:items-start sm:justify-between sm:gap-3">
      <div class="flex min-w-0 flex-1 items-start gap-2.5">
        <span
          aria-hidden="true"
          class="mt-0.5 inline-flex size-6 shrink-0 items-center justify-center rounded-sm border border-line bg-surface font-mono text-caption font-semibold text-ink"
        >
          {{ stage.n }}
        </span>
        <h4 class="min-w-0 flex-1 text-lead text-ink wrap-break-word">
          {{ stage.title }}
        </h4>
      </div>
      <div class="flex flex-wrap items-center gap-2 text-caption text-muted">
        <span
          v-if="stage.who"
          class="inline-flex items-center gap-1.5 rounded-full border border-line bg-surface px-2 py-0.5 text-ink"
          data-testid="plan-stage-who"
        >
          <AgentPortrait :who="stage.who" :size="PORTRAIT_SIZE" />
          {{ roster.nameOf(stage.who) }}
        </span>
        <span v-else class="text-faint" data-testid="plan-stage-who">{{ t('artifacts.planStage.whoNone') }}</span>
        <span
          v-if="stage.model"
          class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-meta text-muted"
        >
          {{ stage.model }}
        </span>
        <span v-if="stage.layer" class="rounded-sm bg-surface-2 px-1.5 py-0.5 text-meta text-muted">{{ stage.layer }}</span>
        <!-- Sem card a etapa só herda o estado do plano, que o cabeçalho já mostra. -->
        <UiBadge v-if="stage.card" :status="stage.status.status" :label="stage.status.label" />
        <UiButton v-if="stage.card" variant="quiet" size="sm" data-testid="stage-open" @press="openCard(stage.card.id)">
          {{ t('artifacts.plan.openCard') }}
        </UiButton>
        <UiEditButton
          v-if="editable"
          :label="t('artifacts.planStage.edit', { title: stage.title })"
          data-testid="plan-stage-edit"
          @press="$emit('edit')"
        />
      </div>
    </header>

    <dl
      v-if="briefRows.length || stage.where.length"
      :class="PLAN_BRIEF_BOX_CLASSES"
      data-testid="plan-stage-brief"
    >
      <template v-for="row in briefRows" :key="row.label">
        <dt :class="FIELD_LABEL_CLASSES">{{ row.label }}</dt>
        <dd v-if="row.value" class="min-w-0 wrap-break-word">
          <PlanRichText :text="row.value" />
        </dd>
        <dd v-else class="text-faint">{{ t('artifacts.planStage.missing') }}</dd>
      </template>
      <template v-if="stage.where.length">
        <dt :class="FIELD_LABEL_CLASSES">{{ t('artifacts.planStage.where') }}</dt>
        <dd class="flex min-w-0 flex-wrap gap-1.5">
          <code v-for="file in stage.where" :key="file" :class="PLAN_FILE_CHIP_CLASSES">{{ file }}</code>
        </dd>
      </template>
    </dl>

    <div v-for="list in lists" :key="list.label" :class="LIST_CONTAINER_CLASSES[list.kind]">
      <p :class="LIST_LABEL_CLASSES[list.kind]">{{ list.label }}</p>
      <component :is="list.numbered ? 'ol' : 'ul'" :class="MD_LIST_CLASSES">
        <li v-for="(value, index) in list.values" :key="`${index}-${value}`" :class="MD_ITEM_CLASSES">
          <span
            v-if="list.numbered"
            aria-hidden="true"
            class="mt-0.5 inline-flex size-5 shrink-0 items-center justify-center rounded-full border border-line bg-surface-2 font-mono text-tiny font-semibold text-ink"
          >
            {{ index + 1 }}
          </span>
          <span v-else aria-hidden="true" :class="LIST_DOT_CLASSES[list.kind as Exclude<ListKind, 'steps'>]" />
          <PlanRichText :text="value" class="min-w-0 flex-1" />
        </li>
      </component>
    </div>

    <div v-if="criteria.length" class="flex flex-col gap-2 border-t border-line/70 pt-2">
      <UiCheckbox
        v-for="criterion in criteria"
        :key="criterion.id"
        :checked="criterion.done"
        @change="backlog.toggleCriterion(stage.card!.id, criterion.id)"
      >
        {{ criterion.text }}
      </UiCheckbox>
    </div>
  </article>
</template>
