<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiChip from '../../ui/UiChip.vue'
import UiSelect from '../../ui/UiSelect.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useRoster } from '../team/useRoster'
import { FIELD_LABEL_CLASSES } from './planClasses'
import type { StageDraft } from './planStageDraft'

export interface EarlierStage {
  key: string
  n: number
  title: string
}

const CONTROL_CLASSES = `w-full min-w-0 rounded-md border border-line bg-surface px-2.5 py-1.5 text-small text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
// O campo cresce com o texto: o prompt da etapa fica inteiro à vista, como no documento.
const TEXTAREA_CLASSES = `${CONTROL_CLASSES} field-sizing-content min-h-9 resize-none`
const ROW_CLASSES = 'grid min-w-0 gap-1 sm:grid-cols-[8.5rem_minmax(0,1fr)] sm:items-start sm:gap-3'
const ROW_LABEL_CLASSES = `${FIELD_LABEL_CLASSES} text-small sm:pt-1.5`

defineProps<{
  index: number
  total: number
  earlier: readonly EarlierStage[]
  started: boolean
  refused: boolean
}>()
const draft = defineModel<StageDraft>('draft', { required: true })
defineEmits<{ move: [offset: number]; remove: [] }>()

const { t } = useI18n()
const roster = useRoster()

const whoOptions = computed(() => {
  const options = [
    { value: '', label: t('artifacts.planStage.whoNone') },
    ...roster.agents.map((agent) => ({ value: agent.id, label: agent.name })),
  ]
  const who = draft.value.who.trim()
  if (who === '' || options.some((option) => option.value === who)) return options
  const resolved = roster.profileOf(who)
  if (resolved) return [...options, { value: who, label: resolved.name }]
  return [...options, { value: who, label: roster.nameOf(who) }]
})

const briefTextFields = computed(() => [
  { key: 'what', label: t('artifacts.planStage.what'), hint: t('artifacts.planStage.whatHint') },
  { key: 'why', label: t('artifacts.planStage.why'), hint: t('artifacts.planStage.whyHint') },
] as const)

const listFields = computed(() => [
  { key: 'tasks', label: t('artifacts.planStage.task'), hint: t('artifacts.planStage.taskHint') },
  { key: 'steps', label: t('artifacts.planStage.steps'), hint: t('artifacts.planStage.stepsHint') },
  { key: 'done', label: t('artifacts.planStage.done'), hint: t('artifacts.planStage.doneHint') },
  { key: 'limits', label: t('artifacts.planStage.limits'), hint: t('artifacts.planStage.limitsHint') },
] as const)

function dependsOn(key: string): boolean {
  return draft.value.after?.includes(key) ?? false
}

// Desmarcar a última dependência volta para a etapa anterior, o padrão do protocolo.
function toggleDependency(key: string): void {
  const current = draft.value.after ?? []
  const next = current.includes(key) ? current.filter((candidate) => candidate !== key) : [...current, key]
  draft.value.after = next.length > 0 ? next : undefined
}
</script>

<template>
  <li
    data-testid="plan-editor-stage"
    :class="['flex min-w-0 flex-col gap-2.5 border-t pt-4', refused ? 'border-danger' : 'border-line']"
  >
    <div class="flex min-w-0 items-center gap-2">
      <span
        aria-hidden="true"
        class="inline-flex size-6 shrink-0 items-center justify-center rounded-sm border border-line bg-surface font-mono text-caption font-semibold text-ink"
      >
        {{ index + 1 }}
      </span>
      <input
        v-model="draft.title"
        data-testid="plan-editor-stage-title"
        :aria-label="t('artifacts.planEditor.stageTitleAria', { index: index + 1 })"
        :placeholder="t('artifacts.editor.titleLabel')"
        :class="[CONTROL_CLASSES, 'font-semibold']"
      />
      <UiButton variant="quiet" size="sm" :aria-label="t('artifacts.planEditor.moveUp')" :disabled="index === 0" @press="$emit('move', -1)">↑</UiButton>
      <UiButton
        variant="quiet"
        size="sm"
        :aria-label="t('artifacts.planEditor.moveDown')"
        :disabled="index === total - 1"
        @press="$emit('move', 1)"
      >↓</UiButton>
      <UiButton
        variant="danger"
        size="sm"
        data-testid="plan-editor-remove"
        :disabled="started"
        :title="started ? t('artifacts.planEditor.startedHint') : undefined"
        @press="$emit('remove')"
      >{{ t('artifacts.planEditor.removeStage') }}</UiButton>
    </div>

    <div :class="ROW_CLASSES">
      <span :class="ROW_LABEL_CLASSES">{{ t('artifacts.planStage.who') }}</span>
      <UiSelect v-model="draft.who" class="sm:max-w-64" :options="whoOptions" :label="t('artifacts.planStage.who')" data-testid="plan-editor-who" />
    </div>

    <label v-for="field in briefTextFields" :key="field.key" :class="ROW_CLASSES">
      <span :class="ROW_LABEL_CLASSES">{{ field.label }}</span>
      <textarea v-model="draft[field.key]" rows="1" :placeholder="field.hint" :class="TEXTAREA_CLASSES" :data-testid="`plan-editor-${field.key}`" />
    </label>

    <div :class="ROW_CLASSES">
      <span :class="ROW_LABEL_CLASSES">{{ t('artifacts.planStage.when') }}</span>
      <p v-if="index === 0" class="text-small text-muted sm:pt-1.5">{{ t('artifacts.planStage.whenStart') }}</p>
      <div v-else class="flex min-w-0 flex-wrap items-center gap-1.5" role="group" :aria-label="t('artifacts.planStage.when')" data-testid="plan-editor-when">
        <UiChip :label="t('artifacts.planStage.whenPreviousOption')" :selected="draft.after === undefined" @press="draft.after = undefined" />
        <UiChip :label="t('artifacts.planStage.whenStartOption')" :selected="draft.after?.length === 0" @press="draft.after = []" />
        <UiChip
          v-for="stage in earlier"
          :key="stage.key"
          :label="`${stage.n}. ${stage.title}`"
          :selected="dependsOn(stage.key)"
          @press="toggleDependency(stage.key)"
        />
      </div>
    </div>

    <label :class="ROW_CLASSES">
      <span :class="ROW_LABEL_CLASSES">{{ t('artifacts.planStage.where') }}</span>
      <textarea v-model="draft.where" rows="1" :placeholder="t('artifacts.planStage.whereHint')" :class="TEXTAREA_CLASSES" data-testid="plan-editor-where" />
    </label>

    <label v-for="field in listFields" :key="field.key" :class="ROW_CLASSES">
      <span :class="ROW_LABEL_CLASSES">{{ field.label }}</span>
      <textarea v-model="draft[field.key]" rows="1" :placeholder="field.hint" :class="TEXTAREA_CLASSES" :data-testid="`plan-editor-${field.key}`" />
    </label>
  </li>
</template>
