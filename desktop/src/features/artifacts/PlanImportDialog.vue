<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiChip from '../../ui/UiChip.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import type { AppPage } from '../../shell/railNav'
import { useNavigation } from '../../shell/useNavigation'
import { ORIGIN_USER, type BacklogItem } from '../backlog/backlogTypes'
import { trapFocus } from '../backlog/dialogFocus'
import PlanBreakdown from '../backlog/PlanBreakdown.vue'
import { breakdownOf } from '../backlog/planBreakdown'
import { parseProposal, type ParsedProposal } from '../backlog/planProposal'
import { useBacklog } from '../backlog/useBacklog'
import { PLAN_LINE_GENERATING, PLAN_STEPS, useItemPlan } from '../backlog/useItemPlan'
import { useProjects } from '../projects/useProjects'
import { agentName, DEFAULT_RECIPIENT } from '../team/agents'
import type { Agent } from '../team/events'
import { useConnection } from '../team/useConnection'
import { useRoster } from '../team/useRoster'
import { pickPlanFile, type ArtifactKindId } from './artifactApi'
import { useArtifacts } from './useArtifacts'
import { extractPlanBlock, titleFromText } from './planMarkdown'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiCloseButton from '../../ui/UiCloseButton.vue'

const OVERLAY_CLASSES = 'fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4'
const FRAME_CLASSES = 'relative border border-line w-160 max-w-full rounded-md bg-surface shadow-paper'
// O backdrop tem p-4 (2rem no total): o diálogo rola por dentro em vez de passar da janela.
const DIALOG_CLASSES = 'flex max-h-[calc(100dvh-2rem)] flex-col gap-3 overflow-y-auto p-5'
const FILE_SOURCE = 'arquivo'
const PASTE_SOURCE = 'colar'
const ORIGIN_STEP = 'origem'
const TRIAGE_STEP = 'triagem'
const BACKLOG_PAGE: AppPage = 'backlog'
// O card de prévia só existe para breakdownOf montar os passos; nada dele é gravado.
const PREVIEW_ITEM_ID = 'importado'
const PASTE_ROWS = 10
const FIRST_FIELD_SELECTOR = 'button, textarea, input'
const LABEL_CLASSES = 'text-label font-medium text-muted'
const CONTROL_CLASSES =
  `w-full min-w-0 rounded-md border border-line bg-surface px-3 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const STATUS_CLASSES = 'text-small font-semibold text-ink'

type Source = typeof FILE_SOURCE | typeof PASTE_SOURCE
type Step = typeof ORIGIN_STEP | typeof TRIAGE_STEP

const emit = defineEmits<{ close: []; done: [itemId: string]; doneDocument: [documentId: string] }>()

const { t } = useI18n()
const artifacts = useArtifacts()
const backlog = useBacklog()
const itemPlan = useItemPlan()
const projects = useProjects()
const roster = useRoster()
const connection = useConnection()
const navigation = useNavigation()
const titleId = useId()
const dialog = ref<HTMLElement>()
let previousFocus: HTMLElement | null = null

const sourceOptions = computed(() => [
  { label: t('artifacts.import.sourceFile'), value: FILE_SOURCE },
  { label: t('artifacts.import.sourcePaste'), value: PASTE_SOURCE },
])

const source = ref<Source>(FILE_SOURCE)
const step = ref<Step>(ORIGIN_STEP)
const fileName = ref('')
const fileText = ref('')
const pasted = ref('')
const title = ref('')
const titleEdited = ref(false)
const agent = ref<Agent>(DEFAULT_RECIPIENT)
const createdId = ref<string | null>(null)
const busy = ref(false)
const error = ref<string | null>(null)
const askingDelete = ref(false)
const expandedSteps = ref(new Set<string>())

const text = computed(() => (source.value === FILE_SOURCE ? fileText.value : pasted.value))
const block = computed(() => extractPlanBlock(text.value))
const detectedArtifact = computed((): { kind: ArtifactKindId | 'plano'; label: string; summary: string; tags: string[] } => {
  const raw = text.value
  const lower = raw.toLowerCase()
  const lines = raw.split(/\r?\n/).map((l) => l.trim())
  const summaryLine =
    lines.find((l) => l !== '' && !l.startsWith('#') && !l.startsWith('```') && !l.startsWith('---')) ?? ''
  const summary = summaryLine.length > 160 ? `${summaryLine.slice(0, 157).trimEnd()}…` : summaryLine
  const tagMatches = [...raw.matchAll(/(?:^|\s)#([a-z0-9_-]{2,24})/gi)].map((m) => m[1]!.toLowerCase())
  const tags = [...new Set(tagMatches)].slice(0, 5)

  if (block.value !== undefined) {
    return { kind: 'plano', label: t('artifacts.kinds.plano'), summary, tags }
  }
  let kind: ArtifactKindId = 'documento'
  if (/^\s*-\s+\[[ xX]\]/m.test(raw)) {
    kind = 'checklist'
  } else if (/\b(decis[aã]o|decision|adr|alternativas|trade-?offs?)\b/i.test(lower)) {
    kind = 'decisao'
  } else if (/\b(arquitetura|architecture|mermaid|diagrama|componentes|fluxo)\b/i.test(lower)) {
    kind = 'arquitetura'
  } else if (/\b(especifica[cç][aã]o|specification|requisitos|requirements|crit[eé]rios)\b/i.test(lower)) {
    kind = 'especificacao'
  }
  const kindInfo = artifacts.kinds.find((k) => k.kind === kind)
  return { kind, label: kindInfo?.label ?? kind, summary, tags }
})
const canContinue = computed(() => text.value.trim() !== '' && title.value.trim() !== '')
const plan = computed(() => (createdId.value === null ? null : itemPlan.planOf(createdId.value)))
const createdItem = computed(() => backlog.items.find((item) => item.id === createdId.value))
const triaging = computed(() => plan.value?.state === 'gerando')
const proposed = computed(() => plan.value?.state === 'proposto')
const triageBlocked = computed(() => busy.value || connection.checking)
const pendingQuestion = computed(() => createdId.value !== null && itemPlan.hasPendingQuestion(createdId.value))
const chosenAgentName = computed(() => roster.profileOf(agent.value)?.name ?? agentName(agent.value))

function previewItem(): BacklogItem {
  return {
    id: PREVIEW_ITEM_ID,
    title: title.value,
    type: 'task',
    state: 'proposto',
    tags: [],
    who: '',
    by: '',
    origin: ORIGIN_USER,
    branch: null,
    worktreePath: null,
  }
}

const exactBreakdown = computed(() =>
  block.value === undefined ? undefined : breakdownOf(previewItem(), parseProposal(block.value), []),
)
const proposedBreakdown = computed(() => {
  const item = createdItem.value
  const proposal: ParsedProposal | undefined = item ? itemPlan.proposalFor(item) : undefined
  return item && proposal ? breakdownOf(item, proposal, []) : undefined
})

watch(text, (next) => {
  if (!titleEdited.value) title.value = titleFromText(next, fileName.value)
})

watch(
  () => projects.selected?.id,
  () => emit('close'),
)

onMounted(async () => {
  previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
  await nextTick()
  dialog.value?.querySelector<HTMLElement>(FIRST_FIELD_SELECTOR)?.focus()
})

onBeforeUnmount(() => {
  previousFocus?.focus()
})

function messageOf(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause)
}

async function run(action: () => Promise<void>): Promise<void> {
  if (busy.value) return
  busy.value = true
  error.value = null
  try {
    await action()
  } catch (cause) {
    error.value = messageOf(cause)
  } finally {
    busy.value = false
  }
}

function pick(): Promise<void> {
  return run(async () => {
    const file = await pickPlanFile()
    if (!file) return
    fileName.value = file.name
    fileText.value = file.text
  })
}

function saveExact(): Promise<void> {
  const protocol = block.value
  if (protocol === undefined) return Promise.resolve()
  return run(async () => {
    const item = await itemPlan.importExact(title.value.trim(), protocol)
    emit('done', item.id)
  })
}

function saveAsIs(): Promise<void> {
  return run(async () => {
    const item = await itemPlan.importExact(title.value.trim(), text.value)
    emit('done', item.id)
  })
}

function importAuto(): Promise<void> {
  if (block.value !== undefined) {
    return saveExact()
  }
  const detected = detectedArtifact.value
  if (detected.kind === 'plano') {
    return saveAsIs()
  }
  const docKind = detected.kind
  return run(async () => {
    const created = await artifacts.create({
      kind: docKind,
      title: title.value.trim(),
      summary: detected.summary,
      body: text.value.trim(),
      tags: detected.tags,
    })
    if (created) {
      emit('doneDocument', created.id)
    }
  })
}

function triage(): Promise<void> {
  if (triageBlocked.value) return Promise.resolve()
  return run(async () => {
    const id = await itemPlan.importFree(title.value.trim(), text.value, agent.value, createdId.value ?? undefined)
    if (id !== undefined) createdId.value = id
  })
}

function answerInCard(): void {
  if (createdId.value === null) return
  backlog.open(createdId.value)
  emit('close')
  navigation.goTo(BACKLOG_PAGE)
}

function accept(): void {
  if (createdId.value === null) return
  itemPlan.accept(createdId.value)
  emit('done', createdId.value)
}

function cancelTriage(): void {
  if (createdId.value === null) return
  itemPlan.cancel(createdId.value)
  askingDelete.value = true
}

function deleteCard(): void {
  if (createdId.value !== null) backlog.remove(createdId.value, true)
  emit('close')
}

function requestClose(): void {
  if (busy.value) return
  if (triaging.value) {
    cancelTriage()
    return
  }
  emit('close')
}
</script>

<template>
  <Teleport to="body">
  <div :class="OVERLAY_CLASSES" @click.self="requestClose">
    <div :class="FRAME_CLASSES">
      <UiCloseButton class="absolute right-3 top-3 z-10" @press="requestClose" />
    <section
      ref="dialog"
      data-testid="plan-import"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      :class="DIALOG_CLASSES"
      @keydown.esc.stop="requestClose"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <b :id="titleId" class="text-control text-ink">{{ t('artifacts.import.title') }}</b>

      <template v-if="step === ORIGIN_STEP">
        <UiSegmented v-model="source" :options="sourceOptions" :label="t('artifacts.import.sourceLabel')" />

        <div v-if="source === FILE_SOURCE" class="flex min-w-0 flex-wrap items-center gap-3">
          <UiButton variant="quiet" size="lg" data-testid="plan-import-pick" :disabled="busy" @press="pick">
            {{ t('artifacts.import.pickFile') }}
          </UiButton>
          <span class="min-w-0 flex-1 truncate text-caption text-muted">{{ fileName || t('artifacts.import.noFile') }}</span>
        </div>
        <label v-else class="flex flex-col gap-1.5">
          <span :class="LABEL_CLASSES">{{ t('artifacts.import.pasteLabel') }}</span>
          <textarea
            v-model="pasted"
            data-testid="plan-import-text"
            :rows="PASTE_ROWS"
            spellcheck="false"
            :placeholder="t('artifacts.import.pastePlaceholder')"
            :class="[CONTROL_CLASSES, 'py-2 font-mono text-small']"
          />
        </label>

        <label class="flex flex-col gap-1.5">
          <span :class="LABEL_CLASSES">{{ t('artifacts.editor.titleLabel') }}</span>
          <input
            v-model="title"
            data-testid="plan-import-title"
            :class="[CONTROL_CLASSES, 'h-9']"
            @input="titleEdited = true"
          />
        </label>
        <p v-if="text.trim() !== ''" class="text-small text-muted" data-testid="artifact-import-detected">
          {{ t('artifacts.import.detectedCategory', { category: detectedArtifact.label }) }}
        </p>
      </template>

      <template v-else-if="block !== undefined">
        <p :class="STATUS_CLASSES" data-testid="plan-import-recognized">{{ t('artifacts.import.recognized') }}</p>
        <PlanBreakdown
          v-if="exactBreakdown && exactBreakdown.steps.length"
          v-model:expanded="expandedSteps"
          :breakdown="exactBreakdown"
          :leader="agentName(DEFAULT_RECIPIENT)"
        />
      </template>

      <template v-else>
        <p :class="STATUS_CLASSES" data-testid="plan-import-free">{{ t('artifacts.import.freeText') }}</p>

        <div v-if="createdId === null || (!triaging && !proposed && !askingDelete)" class="flex flex-col gap-1.5">
          <p class="text-label font-semibold text-ink">{{ t('artifacts.import.agentLabel') }}</p>
          <div class="flex flex-wrap gap-1.5">
            <UiChip
              v-for="profile in roster.agents"
              :key="profile.id"
              :label="profile.name"
              :selected="agent === profile.id"
              @press="agent = profile.id"
            />
          </div>
        </div>

        <div v-if="triaging" class="flex flex-col gap-2" data-testid="plan-import-triaging">
          <p class="text-small text-muted">{{ chosenAgentName }} · {{ PLAN_LINE_GENERATING }}</p>
          <ol class="flex flex-col gap-1 pl-1 text-caption text-muted">
            <li v-for="planStep in PLAN_STEPS" :key="planStep">○ {{ planStep }}</li>
          </ol>
          <div v-if="pendingQuestion" class="flex min-w-0 flex-wrap items-center gap-3 rounded-md bg-surface-2 py-2 pl-3.5 pr-2 text-caption text-ink">
            <p class="min-w-0 flex-1">{{ t('artifacts.import.answerText') }}</p>
            <UiButton variant="quiet" size="sm" data-testid="plan-import-answer" @press="answerInCard">{{ t('artifacts.import.answerLabel') }}</UiButton>
          </div>
        </div>

        <PlanBreakdown
          v-else-if="proposed && proposedBreakdown"
          v-model:expanded="expandedSteps"
          :breakdown="proposedBreakdown"
          :leader="agentName(DEFAULT_RECIPIENT)"
        />

        <div
          v-if="!triaging && plan?.error"
          class="flex min-w-0 flex-wrap items-center gap-3 rounded-md bg-surface-2 py-2 pl-3.5 pr-2 text-caption text-ink"
          role="alert"
        >
          <p class="min-w-0 flex-1">{{ plan.error }}</p>
          <UiButton variant="quiet" size="sm" data-testid="plan-import-retry" :disabled="triageBlocked" @press="triage">
            {{ t('artifacts.plan.retry') }}
          </UiButton>
        </div>
      </template>

      <UiNotice v-if="error" :text="error" role="alert" @close="error = null" />

      <div v-if="askingDelete" class="flex min-w-0 flex-wrap items-center gap-2" role="alert">
        <p class="min-w-0 flex-1 text-caption text-muted">{{ t('artifacts.import.deleteCardMessage') }}</p>
        <UiButton variant="quiet" size="sm" data-testid="plan-import-keep" @press="emit('close')">{{ t('artifacts.import.keepCard') }}</UiButton>
        <UiConfirm
          :label="t('artifacts.import.deleteCard')"
          :message="t('artifacts.import.deleteCardWarning')"
          :confirm-label="t('artifacts.import.deleteCard')"
          @confirm="deleteCard"
        />
      </div>

      <div v-else class="flex flex-wrap justify-end gap-2">
        <UiButton
          v-if="step === TRIAGE_STEP && createdId === null"
          variant="quiet"
          size="lg"
          class="mr-auto"
          :disabled="busy"
          @press="step = ORIGIN_STEP"
        >
          {{ t('common.back') }}
        </UiButton>
        <UiButton variant="quiet" size="lg" data-testid="plan-import-cancel" :disabled="busy" @press="requestClose">
          {{ t('common.cancel') }}
        </UiButton>

        <template v-if="step === ORIGIN_STEP">
          <UiButton
            v-if="block === undefined"
            variant="quiet"
            size="lg"
            data-testid="plan-import-continue"
            :disabled="!canContinue || busy"
            @press="step = TRIAGE_STEP"
          >
            {{ t('artifacts.import.asPlan') }}
          </UiButton>
          <UiButton
            variant="primary"
            size="lg"
            data-testid="artifact-import-submit"
            :disabled="!canContinue || busy"
            @press="importAuto"
          >
            {{ t('artifacts.import.importAction') }}
          </UiButton>
        </template>
        <UiButton
          v-else-if="block !== undefined"
          variant="primary"
          size="lg"
          data-testid="plan-import-save"
          :disabled="busy"
          @press="saveExact"
        >
          {{ t('artifacts.import.savePlan') }}
        </UiButton>
        <template v-else-if="proposed && createdId !== null">
          <UiButton variant="quiet" size="lg" data-testid="plan-import-open" @press="emit('done', createdId)">
            {{ t('artifacts.import.openPlan') }}
          </UiButton>
          <UiButton variant="approve" size="lg" data-testid="plan-import-accept" @press="accept">{{ t('artifacts.import.accept') }}</UiButton>
        </template>
        <template v-else-if="createdId === null">
        <UiButton variant="quiet" size="lg" data-testid="plan-import-save-as-is" :disabled="busy" @press="saveAsIs">
          {{ t('artifacts.import.saveAsIs') }}
        </UiButton>
        <UiButton
          variant="primary"
          size="lg"
          data-testid="plan-import-triage"
          :disabled="triageBlocked"
          @press="triage"
        >
          {{ t('artifacts.import.triageWith', { agent: chosenAgentName }) }}
        </UiButton>
        </template>
      </div>
    </section>
    </div>
  </div>
  </Teleport>
</template>
