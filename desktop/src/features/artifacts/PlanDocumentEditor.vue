<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { BacklogItem } from '../backlog/backlogTypes'
import { parseProposal, serializeProposal, type ParsedProposal } from '../backlog/planProposal'
import { normalizeTag } from '../backlog/tags'
import { useItemPlan } from '../backlog/useItemPlan'
import { useProjects } from '../projects/useProjects'
import { fetchPlanArtifact, isArtifactConflict, startedStageOf, type PlanArtifactDetail } from './artifactApi'
import { FIELD_LABEL_CLASSES, MD_HEADING_MARK_CLASSES, MD_SECTION_CLASSES } from './planClasses'
import { isStageStarted, matchStages } from './planProgress'
import PlanStageFields, { type EarlierStage } from './PlanStageFields.vue'
import { draftsOf, emptyDraft, lotsOf, type StageDraft } from './planStageDraft'

interface EditorStage {
  draft: StageDraft
  // Card da etapa no plano salvo, casado como o backend faz: título primeiro, posição depois.
  cardId?: string
}

const LIST_SEPARATOR = ','
const LIST_JOINER = ', '
const SECTION_MARK = '##'
const STAGE_TITLE_SELECTOR = '[data-testid="plan-editor-stage-title"]'
const CONTROL_CLASSES = `w-full min-w-0 rounded-md border border-line bg-surface px-2.5 py-1.5 text-small text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const SUMMARY_CLASSES = `${CONTROL_CLASSES} field-sizing-content min-h-20 resize-none`
const HEADING_CLASSES = 'text-control font-semibold text-ink'

const props = defineProps<{ item: BacklogItem; artifact: PlanArtifactDetail; stages: BacklogItem[]; focusIndex?: number }>()
const emit = defineEmits<{ close: []; saved: [artifact: PlanArtifactDetail] }>()

const { t } = useI18n()
const itemPlan = useItemPlan()
const projects = useProjects()
const root = ref<HTMLElement>()

const summary = ref('')
const estimate = ref('')
const risk = ref('')
const tagsText = ref('')
const editorStages = ref<EditorStage[]>([])
const baseline = ref({ updatedAt: props.artifact.updatedAt, snapshot: '' })
const saving = ref(false)
const error = ref<string | null>(null)
const conflict = ref(false)
const startedId = ref<string | null>(null)
const askingDiscard = ref(false)

function textToTags(text: string): string[] {
  return [...new Set(text.split(LIST_SEPARATOR).flatMap((raw) => normalizeTag(raw) ?? []))]
}

function proposalOf(): ParsedProposal {
  return {
    estimate: estimate.value.trim(),
    lots: lotsOf(editorStages.value.map((stage) => stage.draft)),
    risk: risk.value.trim(),
    tags: textToTags(tagsText.value),
    summary: summary.value.trim(),
  }
}

function fill(detail: string, updatedAt: number): void {
  const parsed = parseProposal(detail)
  summary.value = parsed.summary
  estimate.value = parsed.estimate
  risk.value = parsed.risk
  tagsText.value = parsed.tags.join(LIST_JOINER)
  const cards = matchStages(props.item.id, props.stages, parsed.lots.map((lot) => lot.title))
  editorStages.value = draftsOf(parsed.lots).map((draft, index) => ({
    draft,
    ...(cards[index] ? { cardId: cards[index]!.id } : {}),
  }))
  baseline.value = { updatedAt, snapshot: serializeProposal(proposalOf()) }
}

fill(props.artifact.detail, props.artifact.updatedAt)

const dirty = computed(() => serializeProposal(proposalOf()) !== baseline.value.snapshot)

// A coluna vem da lista viva do backlog: reflete o que andou depois de a edição começar.
function isStarted(stage: EditorStage): boolean {
  const card = stage.cardId === undefined ? undefined : props.stages.find((candidate) => candidate.id === stage.cardId)
  return card !== undefined && isStageStarted(card)
}

function earlierOf(index: number): EarlierStage[] {
  return editorStages.value
    .slice(0, index)
    .map((stage, position) => ({ key: stage.draft.key, n: position + 1, title: stage.draft.title.trim() }))
    .filter((stage) => stage.title !== '')
}

function addStage(): void {
  editorStages.value = [...editorStages.value, { draft: emptyDraft() }]
  void focusStage(editorStages.value.length - 1)
}

function removeStage(index: number): void {
  editorStages.value = editorStages.value.filter((_, current) => current !== index)
}

function moveStage(index: number, offset: number): void {
  const target = index + offset
  if (target < 0 || target >= editorStages.value.length) return
  const next = [...editorStages.value]
  ;[next[index], next[target]] = [next[target]!, next[index]!]
  editorStages.value = next
}

async function focusStage(index: number): Promise<void> {
  await nextTick()
  const input = root.value?.querySelectorAll<HTMLElement>(STAGE_TITLE_SELECTOR)[index]
  input?.scrollIntoView({ block: 'center' })
  input?.focus()
}

watch(
  () => projects.selected?.id,
  () => emit('close'),
)

onMounted(() => {
  if (props.focusIndex !== undefined) void focusStage(props.focusIndex)
  else root.value?.querySelector<HTMLElement>('textarea')?.focus()
})

function requestClose(): void {
  if (saving.value) return
  if (dirty.value) {
    askingDiscard.value = true
    return
  }
  emit('close')
}

async function submit(): Promise<void> {
  if (saving.value) return
  error.value = null
  conflict.value = false
  startedId.value = null
  saving.value = true
  try {
    const fresh = await itemPlan.edit(props.item.id, serializeProposal(proposalOf()), baseline.value.updatedAt)
    emit('saved', fresh)
  } catch (cause) {
    const message = cause instanceof Error ? cause.message : String(cause)
    if (isArtifactConflict(message)) {
      conflict.value = true
    } else {
      startedId.value = startedStageOf(message) ?? null
      error.value = message
    }
  } finally {
    saving.value = false
  }
}

async function reload(): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined) return
  try {
    const fresh = await fetchPlanArtifact(projectId, props.item.id)
    fill(fresh.detail, fresh.updatedAt)
    conflict.value = false
    error.value = null
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause)
  }
}
</script>

<template>
  <!-- Enter sozinho não salva: só Ctrl/Cmd+Enter, para quebra de linha nunca disparar o salvamento. -->
  <form
    ref="root"
    data-testid="plan-editor"
    :aria-label="t('artifacts.plan.edit')"
    class="flex min-w-0 flex-col gap-6"
    @submit.prevent="submit"
    @keydown.esc.stop="requestClose"
    @keydown.enter.ctrl.exact.prevent="submit"
    @keydown.enter.meta.exact.prevent="submit"
  >
    <label class="flex min-w-0 flex-col gap-1.5">
      <span :class="[FIELD_LABEL_CLASSES, 'text-small']">{{ t('artifacts.editor.summaryLabel') }}</span>
      <textarea v-model="summary" data-testid="plan-editor-summary" :class="SUMMARY_CLASSES" />
    </label>

    <div class="grid min-w-0 gap-3 sm:grid-cols-3">
      <label class="flex min-w-0 flex-col gap-1.5">
        <span :class="[FIELD_LABEL_CLASSES, 'text-small']">{{ t('artifacts.planEditor.estimateLabel') }}</span>
        <input v-model="estimate" :placeholder="t('artifacts.planEditor.estimatePlaceholder')" :class="CONTROL_CLASSES" />
      </label>
      <label class="flex min-w-0 flex-col gap-1.5">
        <span :class="[FIELD_LABEL_CLASSES, 'text-small']">{{ t('artifacts.editor.tagsLabel') }}</span>
        <input v-model="tagsText" :placeholder="t('artifacts.editor.tagsPlaceholder')" :class="CONTROL_CLASSES" />
      </label>
      <label class="flex min-w-0 flex-col gap-1.5">
        <span :class="[FIELD_LABEL_CLASSES, 'text-small']">{{ t('artifacts.plan.risksTitle') }}</span>
        <input v-model="risk" :class="CONTROL_CLASSES" />
      </label>
    </div>

    <section :class="MD_SECTION_CLASSES" :aria-label="t('artifacts.plan.stagesTitle')">
      <h4 :class="HEADING_CLASSES"><span aria-hidden="true" :class="MD_HEADING_MARK_CLASSES">{{ SECTION_MARK }}</span>{{ t('artifacts.plan.stagesTitle') }}</h4>
      <ol class="flex min-w-0 flex-col gap-5">
        <PlanStageFields
          v-for="(stage, index) in editorStages"
          :key="stage.draft.key"
          v-model:draft="stage.draft"
          :index="index"
          :total="editorStages.length"
          :earlier="earlierOf(index)"
          :started="isStarted(stage)"
          :refused="stage.cardId !== undefined && startedId === stage.cardId"
          @move="moveStage(index, $event)"
          @remove="removeStage(index)"
        />
      </ol>
      <div>
        <UiButton variant="quiet" size="sm" data-testid="plan-editor-add" @press="addStage">+ {{ t('artifacts.planEditor.addStage') }}</UiButton>
      </div>
    </section>

    <div class="sticky bottom-0 flex min-w-0 flex-col gap-2 border-t border-line bg-surface py-3">
      <div v-if="conflict" class="flex min-w-0 flex-wrap items-center gap-3 rounded-md bg-surface-2 py-2 pl-3.5 pr-2 text-caption text-ink" role="alert">
        <p class="min-w-0 flex-1">{{ t('artifacts.planEditor.conflictMessage') }}</p>
        <UiButton variant="quiet" size="sm" data-testid="plan-editor-reload" @press="reload">{{ t('artifacts.editor.reload') }}</UiButton>
      </div>
      <UiNotice v-else-if="error" :text="error" role="alert" @close="error = null" />

      <div v-if="askingDiscard" class="flex min-w-0 flex-wrap items-center gap-2" role="alert">
        <p class="min-w-0 flex-1 text-caption text-muted">{{ t('artifacts.planEditor.discardMessage') }}</p>
        <UiButton variant="quiet" size="sm" @press="askingDiscard = false">{{ t('artifacts.editor.keepEditing') }}</UiButton>
        <UiButton variant="danger" size="sm" data-testid="plan-editor-discard" @press="emit('close')">{{ t('artifacts.editor.discard') }}</UiButton>
      </div>
      <div v-else class="flex flex-wrap items-center justify-end gap-2">
        <span class="mr-auto text-meta text-faint">{{ t('artifacts.planEditor.saveHint') }}</span>
        <UiButton variant="quiet" size="sm" :disabled="saving" data-testid="plan-editor-cancel" @press="requestClose">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="primary" size="sm" data-testid="plan-editor-save" :disabled="saving || !dirty" @press="submit">
          {{ saving ? t('common.saving') : t('common.save') }}
        </UiButton>
      </div>
    </div>
  </form>
</template>
