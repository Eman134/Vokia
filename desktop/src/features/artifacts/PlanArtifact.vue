<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiButton from '../../ui/UiButton.vue'
import UiCheckbox from '../../ui/UiCheckbox.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiProgress from '../../ui/UiProgress.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import type { BacklogItem, BacklogState } from '../backlog/backlogTypes'
import type { ParsedProposal } from '../backlog/planProposal'
import { tagLabel } from '../backlog/tags'
import { useBacklog } from '../backlog/useBacklog'
import { useItemPlan } from '../backlog/useItemPlan'
import { useStageFlow } from '../backlog/useStageFlow'
import { useProjects } from '../projects/useProjects'
import MarkdownText from '../team/MarkdownText.vue'
import {
  fetchPlanArtifact,
  planArtifactId,
  savePlanMarkdown,
  setArtifactCriterion,
  type ArtifactCriterion,
  type PlanArtifactDetail,
} from './artifactApi'
import { MD_SECTION_CLASSES, PLAN_SHEET_CLASSES } from './planClasses'
import { planStages } from './planDocument'
import PlanDocumentEditor from './PlanDocumentEditor.vue'
import { planFileName, planToMarkdown } from './planMarkdown'
import { planChip, planProgress } from './planProgress'
import PlanRichText from './PlanRichText.vue'
import PlanStageBlock from './PlanStageBlock.vue'
import PlanTabBar from './PlanTabBar.vue'
import { OVERVIEW_TAB, activeStageIndex, planTabs } from './planTabs'
import { useArtifacts } from './useArtifacts'
import { useOpenCard } from './useOpenCard'

const GENERATING_STATE: BacklogState = 'gerando'
const TAG_MARK = '#'
const META_JOINER = ' · '
const SECTION_HEADING_CLASSES = 'text-card-title text-ink'

const props = defineProps<{
  item: BacklogItem
  proposal: ParsedProposal
  state: BacklogState
  stages: BacklogItem[]
}>()
const emit = defineEmits<{ removed: []; editing: [active: boolean] }>()

const { t } = useI18n()
const backlog = useBacklog()
const artifactsStore = useArtifacts()
const itemPlan = useItemPlan()
const projects = useProjects()
const openCard = useOpenCard()

const artifact = ref<PlanArtifactDetail | null>(null)
const loadError = ref<string | null>(null)
const notice = ref<string | null>(null)
const downloading = ref(false)
const editing = ref(false)
watch(editing, (active) => emit('editing', active))
const activeTab = ref(OVERVIEW_TAB)
let loadSeq = 0

const canEdit = computed(() => artifact.value !== null && props.state !== GENERATING_STATE)
const progress = computed(() => planProgress(props.stages))
const chip = computed(() => planChip(props.state, props.item.column))
const loading = computed(() => artifact.value === null && loadError.value === null && props.state !== GENERATING_STATE)
const stageFlow = useStageFlow()
const stageViews = computed(() => planStages(props.item, props.proposal, props.stages, stageFlow.value))
const tabs = computed(() => planTabs(stageViews.value, t('artifacts.plan.overviewTab')))
const activeStage = computed(() => stageViews.value[activeStageIndex(activeTab.value)])
const estimate = computed(() => props.proposal.estimate || props.item.estimate || '')
const metaLine = computed(() =>
  [
    estimate.value && t('artifacts.plan.estimate', { estimate: estimate.value }),
    progress.value && t('artifacts.plan.stagesDone', { done: progress.value.done, total: progress.value.total }),
  ]
    .filter(Boolean)
    .join(META_JOINER),
)

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

// Respostas fora de ordem (outra carga começou depois) são descartadas.
async function load(): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined || props.state === GENERATING_STATE) return
  const seq = (loadSeq += 1)
  try {
    const fresh = await fetchPlanArtifact(projectId, props.item.id)
    if (seq !== loadSeq) return
    artifact.value = fresh
    loadError.value = null
  } catch (error) {
    if (seq === loadSeq) loadError.value = messageOf(error)
  }
}

watch(tabs, (current) => {
  if (!current.some((tab) => tab.id === activeTab.value)) activeTab.value = OVERVIEW_TAB
})

onMounted(load)
// set_artifact_criterion e update_item_plan avisam por backlog-changed, que troca a lista inteira de itens.
watch(() => backlog.items, load)
watch(() => props.state, load)

async function toggleCriterion(criterion: ArtifactCriterion): Promise<void> {
  const projectId = projects.selected?.id
  const current = artifact.value
  if (projectId === undefined || !current) return
  const done = !criterion.done
  criterion.done = done
  try {
    await setArtifactCriterion(projectId, current.id, criterion.id, done)
  } catch (error) {
    criterion.done = !done
    notice.value = messageOf(error)
  }
}

async function download(): Promise<void> {
  const current = artifact.value
  if (!current || downloading.value) return
  downloading.value = true
  notice.value = null
  try {
    const content = planToMarkdown({
      item: props.item,
      proposal: props.proposal,
      rawText: current.detail || itemPlan.planOf(props.item.id).proposal || '',
      stages: props.stages,
      criteria: current.criteria,
      state: props.state,
    })
    const path = await savePlanMarkdown(planFileName(props.item), content)
    if (path) notice.value = t('artifacts.plan.savedNotice', { path })
  } catch (error) {
    notice.value = messageOf(error)
  } finally {
    downloading.value = false
  }
}

async function remove(): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined) return
  if (!(await artifactsStore.remove(planArtifactId(props.item.id)))) {
    notice.value = artifactsStore.error
    return
  }
  await backlog.load(projectId)
  emit('removed')
}

function saved(fresh: PlanArtifactDetail): void {
  artifact.value = fresh
  editing.value = false
}
</script>

<template>
  <article :class="PLAN_SHEET_CLASSES" :aria-label="t('artifacts.plan.detailAria', { title: item.title })">
    <header class="flex min-w-0 flex-col gap-4 border-b border-line pb-5">
      <div class="sticky top-0 z-10 flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-2 border-b border-line/60 bg-surface/95 py-2 text-caption text-muted backdrop-blur-xs">
        <span>{{ t('artifacts.plan.breadcrumb') }}</span>
        <span class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-meta text-ink">{{ item.id }}</span>
        <UiBadge :status="chip.status" :label="chip.label" />
        <span class="ml-auto flex flex-wrap items-center gap-1 rounded-sm border border-line/80 bg-paper/60 p-0.5">
          <UiButton variant="quiet" size="sm" data-testid="plan-open-card" @press="openCard(item.id)">{{ t('artifacts.plan.openCard') }}</UiButton>
          <UiButton
            variant="quiet"
            size="sm"
            data-testid="plan-download"
            :aria-label="t('artifacts.plan.downloadAria')"
            :disabled="!artifact || downloading"
            @press="download"
          >{{ t('artifacts.plan.download') }}</UiButton>
          <UiButton variant="quiet" size="sm" data-testid="plan-edit" :disabled="!canEdit || editing" @press="editing = true">
            {{ t('artifacts.plan.edit') }}
          </UiButton>
          <UiConfirm
            :label="t('common.delete')"
            :message="t('artifacts.document.deleteMessage')"
            :confirm-label="t('artifacts.document.deleteConfirm')"
            :busy="artifactsStore.saving"
            @confirm="remove"
          />
        </span>
      </div>
      <div class="flex min-w-0 flex-col gap-1.5">
        <h3 class="min-w-0 text-page text-ink wrap-break-word">
          {{ item.title }}
        </h3>
        <UiHandLine class="h-1.5 w-full max-w-44 text-graphite" />
      </div>
      <div v-if="metaLine" class="flex min-w-0 flex-col gap-2 rounded-sm border border-line/80 bg-surface-2/60 px-3.5 py-2.5">
        <div class="flex min-w-0 flex-wrap items-center justify-between gap-2">
          <p class="text-caption font-medium text-muted" data-testid="plan-meta">
            {{ metaLine }}
          </p>
          <span v-if="progress" class="font-mono text-caption font-semibold text-ink">{{ progress.percent }}%</span>
        </div>
        <UiProgress v-if="progress" :value="progress.percent" pencil />
      </div>
    </header>

    <UiNotice v-if="notice" :text="notice" data-testid="plan-notice" @close="notice = null" />
    <div v-if="loadError" class="flex min-w-0 flex-wrap items-center gap-3 rounded-md bg-surface-2 py-2 pl-3.5 pr-2 text-caption text-ink" role="alert">
      <p class="min-w-0 flex-1">{{ loadError }}</p>
      <UiButton variant="quiet" size="sm" data-testid="plan-retry" @press="load">{{ t('artifacts.plan.retry') }}</UiButton>
    </div>
    <UiSkeleton v-else-if="loading" type="heading, paragraph, card" />

    <PlanDocumentEditor
      v-if="editing && artifact"
      :item="item"
      :artifact="artifact"
      :stages="stages"
      v-model:active-tab="activeTab"
      @close="editing = false"
      @saved="saved"
    />

    <template v-else>
      <PlanTabBar v-if="stageViews.length" v-model:active="activeTab" :tabs="tabs" :ariaLabel="t('artifacts.plan.tabsAria')" />

      <PlanStageBlock
        v-if="activeStage"
        :key="activeStage.key"
        :stage="activeStage"
        :editable="canEdit && activeStage.fromPlan"
        role="tabpanel"
        @edit="editing = true"
      />

      <template v-else>
        <MarkdownText v-if="proposal.summary" :text="proposal.summary" data-testid="plan-summary" />

        <section
          v-if="artifact?.criteria.length || item.criteria?.length"
          :aria-label="t('artifacts.plan.criteriaTitle')"
          :class="MD_SECTION_CLASSES"
        >
          <h4 :class="SECTION_HEADING_CLASSES">{{ t('artifacts.plan.criteriaTitle') }}</h4>
          <ul v-if="artifact?.criteria.length" class="flex flex-col gap-2 rounded-sm border border-line/80 bg-paper/60 p-3.5" data-testid="plan-criteria">
            <li v-for="criterion in artifact.criteria" :key="criterion.id">
              <UiCheckbox :checked="criterion.done" @change="toggleCriterion(criterion)">{{ criterion.text }}</UiCheckbox>
            </li>
          </ul>
          <template v-if="item.criteria?.length">
            <p class="text-small font-semibold text-muted">{{ t('artifacts.plan.cardCriteriaTitle') }}</p>
            <ul class="flex flex-col gap-2 rounded-sm border border-line/80 bg-paper/60 p-3.5" data-testid="plan-card-criteria">
              <li v-for="criterion in item.criteria" :key="criterion.id">
                <UiCheckbox :checked="criterion.done" @change="backlog.toggleCriterion(item.id, criterion.id)">{{ criterion.text }}</UiCheckbox>
              </li>
            </ul>
          </template>
        </section>

        <section v-if="proposal.risk" :aria-label="t('artifacts.plan.risksTitle')" :class="MD_SECTION_CLASSES">
          <h4 :class="SECTION_HEADING_CLASSES">{{ t('artifacts.plan.risksTitle') }}</h4>
          <div class="rounded-sm border-l-2 border-warn bg-warn-soft/45 px-3.5 py-2.5">
            <PlanRichText :text="proposal.risk" />
          </div>
        </section>

        <p v-if="proposal.tags.length" class="flex min-w-0 flex-wrap gap-2 border-t border-line pt-4 font-mono text-meta text-muted" data-testid="plan-tags">
          <span
            v-for="tag in proposal.tags"
            :key="tag"
            class="rounded-full border border-line bg-surface-2 px-2.5 py-0.5"
          >
            <span aria-hidden="true" class="text-faint">{{ TAG_MARK }}</span>{{ tagLabel(tag) }}
          </span>
        </p>
      </template>
    </template>
  </article>
</template>
