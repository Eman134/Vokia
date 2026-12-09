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
import { FIELD_LABEL_CLASSES, MD_HEADING_CLASSES, MD_HEADING_MARK_CLASSES, MD_ITEM_CLASSES, MD_LIST_CLASSES, MD_MARK_CLASSES } from './planClasses'
import { useOpenCard } from './useOpenCard'

const PORTRAIT_SIZE = 20
const BULLET = '-'
const HEADING_MARK = '###'
const CODE_CLASSES = 'rounded-sm bg-surface-2 px-1.5 font-mono text-meta text-ink'

const props = defineProps<{ stage: PlanStageView; editable: boolean }>()
defineEmits<{ edit: [] }>()

const { t } = useI18n()
const backlog = useBacklog()
const roster = useRoster()
const openCard = useOpenCard()

// O quê e Por quê são obrigatórios na delegação: numa etapa do plano, vazios ficam visíveis como pendência.
const briefRows = computed(() => [
  { label: t('artifacts.planStage.what'), value: props.stage.what, required: props.stage.fromPlan },
  { label: t('artifacts.planStage.why'), value: props.stage.why, required: props.stage.fromPlan },
  { label: t('artifacts.planStage.when'), value: props.stage.when, required: false },
].filter((row) => row.required || row.value !== ''))

const lists = computed(() =>
  [
    { label: t('artifacts.planStage.task'), values: props.stage.tasks, numbered: false },
    { label: t('artifacts.planStage.steps'), values: props.stage.steps, numbered: true },
    { label: t('artifacts.planStage.done'), values: props.stage.done, numbered: false },
    { label: t('artifacts.planStage.limits'), values: props.stage.limits, numbered: false },
  ].filter((list) => list.values.length > 0),
)
const criteria = computed(() => props.stage.card?.criteria ?? [])
</script>

<template>
  <article
    :aria-label="t('artifacts.plan.stageAria', { title: stage.title })"
    data-testid="plan-stage"
    class="flex min-w-0 flex-col gap-3 border-t border-line pt-4"
  >
    <header class="flex min-w-0 flex-col gap-1.5 sm:flex-row sm:items-start sm:gap-3">
      <h4 :class="[MD_HEADING_CLASSES, 'flex-1']">
        <span aria-hidden="true" :class="MD_HEADING_MARK_CLASSES">{{ HEADING_MARK }}</span>{{ stage.n }}. {{ stage.title }}
      </h4>
      <div class="flex flex-wrap items-center gap-2 text-caption text-muted">
        <span v-if="stage.who" class="inline-flex items-center gap-1.5 text-ink" data-testid="plan-stage-who">
          <AgentPortrait :who="stage.who" :size="PORTRAIT_SIZE" />
          {{ roster.nameOf(stage.who) }}
        </span>
        <span v-else class="text-faint" data-testid="plan-stage-who">{{ t('artifacts.planStage.whoNone') }}</span>
        <span v-if="stage.model" class="font-mono text-meta text-faint">{{ stage.model }}</span>
        <span v-if="stage.layer">{{ stage.layer }}</span>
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
      class="grid min-w-0 grid-cols-[max-content_minmax(0,1fr)] gap-x-3 gap-y-1 text-small text-ink" data-testid="plan-stage-brief">
      <template v-for="row in briefRows" :key="row.label">
        <dt :class="FIELD_LABEL_CLASSES">{{ row.label }}</dt>
        <dd v-if="row.value" class="whitespace-pre-wrap wrap-break-word">{{ row.value }}</dd>
        <dd v-else class="text-faint">{{ t('artifacts.planStage.missing') }}</dd>
      </template>
      <template v-if="stage.where.length">
        <dt :class="FIELD_LABEL_CLASSES">{{ t('artifacts.planStage.where') }}</dt>
        <dd class="flex min-w-0 flex-wrap gap-1">
          <code v-for="file in stage.where" :key="file" :class="CODE_CLASSES">{{ file }}</code>
        </dd>
      </template>
    </dl>

    <div v-for="list in lists" :key="list.label" class="flex min-w-0 flex-col gap-1 text-small text-ink">
      <p :class="FIELD_LABEL_CLASSES">{{ list.label }}</p>
      <component :is="list.numbered ? 'ol' : 'ul'" :class="MD_LIST_CLASSES">
        <li v-for="(value, index) in list.values" :key="`${index}-${value}`" :class="MD_ITEM_CLASSES">
          <span aria-hidden="true" :class="MD_MARK_CLASSES">{{ list.numbered ? `${index + 1}.` : BULLET }}</span>
          <span class="min-w-0 flex-1">{{ value }}</span>
        </li>
      </component>
    </div>

    <div v-if="criteria.length" class="flex flex-col gap-2">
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
