<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import { DOT_GRID_CLASSES } from '../../ui/dotGrid'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSelect from '../../ui/UiSelect.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { PAGE_LABELS } from '../../shell/railNav'
import { useNavigation } from '../../shell/useNavigation'
import { useBacklog } from '../backlog/useBacklog'
import { parseProposal } from '../backlog/planProposal'
import { useItemPlan } from '../backlog/useItemPlan'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import { fetchArtifact, planArtifactId, savePlanMarkdown, type ArtifactDocument, type ArtifactSummary } from './artifactApi'
import { ALL_STATES, groupEntries, matchesQuery, matchesState, type BrowsableArtifact, type StateFilter } from './artifactBrowse'
import ArtifactCard from './ArtifactCard.vue'
import ArtifactContextMenu from './ArtifactContextMenu.vue'
import ArtifactDocumentView from './ArtifactDocumentView.vue'
import ArtifactEditorDialog from './ArtifactEditorDialog.vue'
import ArtifactListRow from './ArtifactListRow.vue'
import { groupLabel, kindTabLabel, layoutOptions, stateFilterOptions } from './artifactsCopy'
import { DEFAULT_VIEW, readView, writeView, type ArtifactsView } from './artifactsView'
import PlanArtifact from './PlanArtifact.vue'
import PlanCard from './PlanCard.vue'
import PlanImportDialog from './PlanImportDialog.vue'
import { planChip, planProgressOrCriteria, stagesOf } from './planProgress'
import { useArtifacts } from './useArtifacts'

const PAGE_CLASSES = `flex min-w-0 flex-1 flex-col gap-4.5 overflow-y-auto ${PAGE_INSET_CLASSES}`
const AREA_CLASSES = 'relative flex flex-1 flex-col'
const GRID_CLASSES = 'relative grid grid-cols-[repeat(auto-fill,minmax(min(280px,100%),1fr))] gap-3.5 p-2'
const LIST_CLASSES = 'relative flex flex-col rounded-md border border-line bg-surface'
const GROUPS_CLASSES = 'relative flex flex-col gap-5'
const GROUP_TITLE_CLASSES = 'flex items-baseline gap-2 px-2 text-card-title text-ink'
const GROUP_TOGGLE_CLASSES = `flex w-fit cursor-pointer disabled:cursor-not-allowed items-baseline gap-2 rounded-sm px-2 text-card-title text-ink ${INK_FOCUS_CLASSES}`
const GROUP_COUNT_CLASSES = 'text-caption text-muted'
const SEARCH_CLASSES = `h-9 w-full min-w-0 rounded-md border border-line bg-surface pl-3 pr-8 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const SEARCH_CLEAR_CLASSES = `absolute right-1.5 top-1/2 -translate-y-1/2 cursor-pointer rounded-sm px-1.5 text-muted hover:text-ink ${INK_FOCUS_CLASSES}`
const CLOSED_GROUP = 'concluidos'
const EMPTY_AREA_CLASSES = 'relative flex flex-1 items-center justify-center'
const ALL_FILTER = 'todos'
const PLANS_FILTER = 'planos'
const ALL_GROUPS_FILTER = '__all__'
const UNGROUPED_FILTER = '__ungrouped__'
const PLAN_SOURCE = 'plano'
const DOCUMENT_SOURCE = 'documento'
const GENERATING_STATE = 'gerando'
const EMPTY_PROPOSAL = parseProposal('')

interface Opened {
  source: typeof PLAN_SOURCE | typeof DOCUMENT_SOURCE
  id: string
}

const { t } = useI18n()
const backlog = useBacklog()
const itemPlan = useItemPlan()
const artifacts = useArtifacts()
const projectsStore = useProjects()
const navigation = useNavigation()

// Planos ainda sendo escritos (inclusive os importados) entram na grade para não sumirem até o agente responder.
const plans = computed(() =>
  backlog.items.flatMap((item) => {
    const proposal = itemPlan.proposalFor(item)
    const state = itemPlan.stateFor(item)
    return proposal || state === GENERATING_STATE
      ? [{ item, proposal: proposal ?? EMPTY_PROPOSAL, state, stages: stagesOf(backlog.items, item.id) }]
      : []
  }),
)
const documents = computed(() => [...artifacts.documents].sort((a, b) => b.updatedAt - a.updatedAt))
const total = computed(() => plans.value.length + documents.value.length)

function kindLabelOf(kind: string): string {
  return artifacts.kinds.find((info) => info.kind === kind)?.label ?? kind
}

const filter = ref<string>(ALL_FILTER)
const groupFilter = ref<string>(ALL_GROUPS_FILTER)
const creatingGroup = ref(false)
const newGroupName = ref('')
const renamingGroupId = ref<string | null>(null)
const renameGroupName = ref('')

const ungroupedCount = computed(() => documents.value.filter((doc) => !doc.groupId).length)
function groupDocumentCount(groupId: string): number {
  return documents.value.filter((doc) => doc.groupId === groupId).length
}
const activeCustomGroup = computed(() =>
  artifacts.groups.find((group) => group.id === groupFilter.value) ?? null,
)

async function submitCreateGroup(): Promise<void> {
  const name = newGroupName.value.trim()
  if (!name) return
  const created = await artifacts.createGroup({ name })
  if (created) {
    newGroupName.value = ''
    creatingGroup.value = false
    groupFilter.value = created.id
  }
}

function startRenameGroup(): void {
  if (!activeCustomGroup.value) return
  renamingGroupId.value = activeCustomGroup.value.id
  renameGroupName.value = activeCustomGroup.value.name
}

async function submitRenameGroup(): Promise<void> {
  const id = renamingGroupId.value
  const name = renameGroupName.value.trim()
  if (!id || !name) return
  const updated = await artifacts.updateGroup(id, { name })
  if (updated) {
    renamingGroupId.value = null
    renameGroupName.value = ''
  }
}

async function removeActiveGroup(): Promise<void> {
  const active = activeCustomGroup.value
  if (!active) return
  const ok = await artifacts.deleteGroup(active.id)
  if (ok) groupFilter.value = ALL_GROUPS_FILTER
}

watch(
  () => artifacts.groups,
  (list) => {
    if (
      groupFilter.value !== ALL_GROUPS_FILTER &&
      groupFilter.value !== UNGROUPED_FILTER &&
      !list.some((group) => group.id === groupFilter.value)
    ) {
      groupFilter.value = ALL_GROUPS_FILTER
    }
  },
)
const filterOptions = computed<{ value: string; label: string }[]>(() => {
  const options = [
    { value: ALL_FILTER, label: `${t('artifacts.all')} ${total.value}` },
    { value: PLANS_FILTER, label: `${t('artifacts.plans')} ${plans.value.length}` },
  ]
  for (const info of artifacts.kinds) {
    const count = documents.value.filter((document) => document.kind === info.kind).length
    if (count > 0) options.push({ value: info.kind, label: `${kindTabLabel(info.kind, info.label)} ${count}` })
  }
  return options
})
// Um tipo que ficou sem itens some do filtro; se estava selecionado, a tela volta para "Todos".
watch(filterOptions, (options) => {
  if (!options.some((option) => option.value === filter.value)) filter.value = ALL_FILTER
})

type PlanView = (typeof plans.value)[number]
interface CatalogEntry extends BrowsableArtifact {
  plan?: PlanView
  document?: ArtifactSummary
  archivedAt?: number | null
}

const view = ref<ArtifactsView>({ ...DEFAULT_VIEW })
// A busca, o estado, a visualização e o recolhido valem por projeto; a aba de tipo não é salva.
watch(
  () => projectsStore.selected?.id,
  (projectId) => {
    view.value = projectId === undefined ? { ...DEFAULT_VIEW } : readView(projectId)
  },
  { immediate: true },
)
watch(
  view,
  (next) => {
    const projectId = projectsStore.selected?.id
    if (projectId !== undefined) writeView(projectId, next)
  },
  { deep: true },
)

const catalog = computed<CatalogEntry[]>(() => [
  ...plans.value.map((plan) => ({
    key: `${PLAN_SOURCE}:${plan.item.id}`,
    id: plan.item.id,
    title: plan.item.title,
    summary: plan.proposal.summary,
    state: plan.state,
    column: plan.item.column,
    updatedAt: artifacts.planUpdatedAt[planArtifactId(plan.item.id)],
    archivedAt: artifacts.planArchivedAt[planArtifactId(plan.item.id)] ?? null,
    plan,
  })),
  ...documents.value.map((document) => ({
    key: `${DOCUMENT_SOURCE}:${document.id}`,
    id: document.id,
    title: document.title,
    summary: document.summary,
    updatedAt: document.updatedAt,
    archivedAt: document.archivedAt ?? null,
    document,
  })),
])

function inTab(entry: CatalogEntry): boolean {
  if (filter.value === ALL_FILTER) return true
  if (filter.value === PLANS_FILTER) return entry.plan !== undefined
  return entry.document?.kind === filter.value
}

function inGroup(entry: CatalogEntry): boolean {
  if (groupFilter.value === ALL_GROUPS_FILTER) return true
  if (groupFilter.value === UNGROUPED_FILTER) return entry.document ? !entry.document.groupId : true
  return entry.document?.groupId === groupFilter.value
}

const filtering = computed(() => view.value.query.trim() !== '' || view.value.state !== ALL_STATES || groupFilter.value !== ALL_GROUPS_FILTER)
const groups = computed(() =>
  groupEntries(
    catalog.value.filter(
      (entry) =>
        !entry.archivedAt && inTab(entry) && inGroup(entry) && matchesQuery(entry, view.value.query) && matchesState(entry, view.value.state),
    ),
  ),
)
const archivedEntries = computed(() =>
  catalog.value.filter(
    (entry) =>
      Boolean(entry.archivedAt) && inTab(entry) && inGroup(entry) && matchesQuery(entry, view.value.query) && matchesState(entry, view.value.state),
  ),
)
const showArchived = ref(false)
const showGroupTitles = computed(() => groups.value.length > 1 || groups.value[0]?.id === CLOSED_GROUP)
const stateOptions = computed(() => stateFilterOptions())
const viewLayoutOptions = computed(() => layoutOptions())
const stateModel = computed({
  get: (): StateFilter => view.value.state,
  set: (value) => {
    view.value.state = stateOptions.value.find((option) => option.value === value)?.value ?? ALL_STATES
  },
})

// Com busca ou filtro ativo, o grupo recolhido abre à força: um resultado escondido pareceria "nada encontrado".
function groupOpen(id: string): boolean {
  return id !== CLOSED_GROUP || filtering.value || view.value.doneOpen
}

function clearFilters(): void {
  view.value.query = ''
  view.value.state = ALL_STATES
  groupFilter.value = ALL_GROUPS_FILTER
}

function kindOf(entry: CatalogEntry): string {
  return entry.document ? kindLabelOf(entry.document.kind) : t('artifacts.planKindLabel')
}

function chipOf(entry: CatalogEntry): ReturnType<typeof planChip> | undefined {
  return entry.plan ? planChip(entry.plan.state, entry.plan.item.column) : undefined
}

function progressOf(entry: CatalogEntry): string | undefined {
  if (entry.plan) {
    const progress = planProgressOrCriteria(
      entry.plan.stages,
      artifacts.progress[planArtifactId(entry.plan.item.id)],
      entry.plan.item.criteria,
    )
    if (!progress) return undefined
    const key = progress.kind === 'stages' ? 'artifacts.progressStages' : 'artifacts.progressCriteria'
    return t(key, { done: progress.done, total: progress.total })
  }
  const checklist = entry.document ? artifacts.progress[entry.document.id] : undefined
  return checklist && checklist.total > 0 ? t('artifacts.progressItems', { done: checklist.done, total: checklist.total }) : undefined
}

function openEntry(entry: CatalogEntry): void {
  if (entry.plan) opened.value = { source: PLAN_SOURCE, id: entry.plan.item.id }
  else if (entry.document) openDocument(entry.document.id)
}

const pendingPlanId = navigation.takePendingPlanId()
const pendingDocId = navigation.takePendingArtifactDocumentId()
const pendingGroupId = navigation.takePendingArtifactGroupId()
if (pendingGroupId !== null) groupFilter.value = pendingGroupId
const opened = ref<Opened | null>(
  pendingPlanId !== null
    ? { source: PLAN_SOURCE, id: pendingPlanId }
    : pendingDocId !== null
      ? { source: DOCUMENT_SOURCE, id: pendingDocId }
      : null,
)
if (pendingDocId !== null && artifacts.loadedProjectId !== null) {
  void artifacts.openDocument(pendingDocId)
}
watch(
  () => navigation.pendingArtifactPlanId,
  (nextId) => {
    if (nextId === null) return
    const id = navigation.takePendingPlanId()
    opened.value = id === null ? null : { source: PLAN_SOURCE, id }
  },
)
watch(
  () => navigation.pendingArtifactDocumentId,
  (nextId) => {
    if (nextId === null) return
    const id = navigation.takePendingArtifactDocumentId()
    if (id !== null) openDocument(id)
  },
)
watch(
  () => navigation.pendingArtifactGroupId,
  (nextId) => {
    if (nextId === null) return
    const id = navigation.takePendingArtifactGroupId()
    if (id !== null) {
      back()
      groupFilter.value = id
    }
  },
)
watch(
  () => artifacts.loadedProjectId,
  (projectId) => {
    if (projectId !== null && opened.value?.source === DOCUMENT_SOURCE && artifacts.current?.id !== opened.value.id) {
      void artifacts.openDocument(opened.value.id)
    }
  },
)
const openedPlan = computed(() =>
  opened.value?.source === PLAN_SOURCE ? plans.value.find((plan) => plan.item.id === opened.value?.id) : undefined,
)
const openedDocument = computed(() =>
  opened.value?.source === DOCUMENT_SOURCE && artifacts.current?.id === opened.value.id ? artifacts.current : null,
)
const viewingDocument = computed(() => opened.value?.source === DOCUMENT_SOURCE)

function openDocument(id: string): void {
  opened.value = { source: DOCUMENT_SOURCE, id }
  void artifacts.openDocument(id)
}

function back(): void {
  artifacts.closeDocument()
  opened.value = null
}

// O documento aberto sumiu (excluído por outro lado): volta para a lista em vez de ficar numa tela vazia.
watch(
  () => artifacts.current,
  (current) => {
    if (viewingDocument.value && current === null && !artifacts.opening && !artifacts.error) back()
  },
)
watch(
  () => projectsStore.selected?.id,
  () => {
    opened.value = null
  },
)

const editor = ref<{ document?: ArtifactDocument } | null>(null)
const importing = ref(false)
const contextMenu = ref<{ x: number; y: number; entry: CatalogEntry } | null>(null)
const feed = useFeed()
const actionFeedback = ref<string | null>(null)

watch(
  () => artifacts.error,
  (msg) => {
    if (msg) {
      feed.notify(msg)
      artifacts.clearFeedback()
    }
  },
  { immediate: true },
)

watch(actionFeedback, (msg) => {
  if (msg) {
    feed.notify(msg)
    actionFeedback.value = null
  }
})

function openContextMenu(event: MouseEvent, entry: CatalogEntry): void {
  contextMenu.value = { x: event.clientX, y: event.clientY, entry }
}

function closeContextMenu(): void {
  contextMenu.value = null
}

function contextOpen(): void {
  const entry = contextMenu.value?.entry
  closeContextMenu()
  if (entry) openEntry(entry)
}

async function contextCopyMention(): Promise<void> {
  const entry = contextMenu.value?.entry
  closeContextMenu()
  if (!entry) return
  const artifactId = entry.plan ? planArtifactId(entry.id) : entry.id
  const mention = `[${entry.title}](artifact:${artifactId})`
  try {
    await navigator.clipboard.writeText(mention)
    actionFeedback.value = t('artifacts.contextMenu.mentionCopied')
    setTimeout(() => {
      if (actionFeedback.value === t('artifacts.contextMenu.mentionCopied')) actionFeedback.value = null
    }, 2500)
  } catch {
    actionFeedback.value = t('artifacts.contextMenu.copyFailed')
  }
}

async function contextEdit(): Promise<void> {
  const entry = contextMenu.value?.entry
  closeContextMenu()
  if (!entry?.document || artifacts.loadedProjectId === null) return
  try {
    const doc = await fetchArtifact(artifacts.loadedProjectId, entry.document.id)
    editor.value = { document: doc }
  } catch {
    // Error handled in store
  }
}

async function contextExport(): Promise<void> {
  const entry = contextMenu.value?.entry
  closeContextMenu()
  if (!entry) return
  const safeName = (entry.title || entry.id).replace(/[\\/:*?"<>|]+/g, '-').trim() || 'artifact'
  if (entry.plan) {
    await savePlanMarkdown(`${safeName}.md`, entry.plan.item.plan ?? '')
    return
  }
  if (entry.document && artifacts.loadedProjectId !== null) {
    const doc = await fetchArtifact(artifacts.loadedProjectId, entry.document.id)
    const header = `# ${doc.title}\n\n${doc.summary ? `> ${doc.summary}\n\n` : ''}`
    await savePlanMarkdown(`${safeName}.md`, `${header}${doc.body}`)
  }
}

async function contextArchive(): Promise<void> {
  const entry = contextMenu.value?.entry
  closeContextMenu()
  if (!entry) return
  const artifactId = entry.plan ? planArtifactId(entry.id) : entry.id
  await artifacts.setArchived(artifactId, !entry.archivedAt)
}

async function contextDelete(): Promise<void> {
  const entry = contextMenu.value?.entry
  closeContextMenu()
  if (!entry) return
  const artifactId = entry.plan ? planArtifactId(entry.id) : entry.id
  if (opened.value && (opened.value.id === entry.id || opened.value.id === artifactId)) {
    back()
  }
  await artifacts.remove(artifactId)
}

function imported(itemId: string): void {
  importing.value = false
  artifacts.closeDocument()
  opened.value = { source: PLAN_SOURCE, id: itemId }
}

function importedDocument(documentId: string): void {
  importing.value = false
  openDocument(documentId)
}

function openCreate(): void {
  editor.value = {}
}

function openEdit(): void {
  if (artifacts.current) editor.value = { document: artifacts.current }
}

function saved(document: ArtifactDocument): void {
  const created = editor.value?.document === undefined
  editor.value = null
  if (created) openDocument(document.id)
}
</script>

<template>
  <section :class="PAGE_CLASSES">
    <UiPageHeader :title="PAGE_LABELS.canvas">
      <template #actions>
        <UiButton
          v-if="!opened"
          variant="quiet"
          size="lg"
          data-testid="plan-import-open-dialog"
          :disabled="!projectsStore.selected"
          @press="importing = true"
        >
          {{ t('artifacts.import.button') }}
        </UiButton>
        <UiCreateButton v-if="!opened" :disabled="!projectsStore.selected" @press="openCreate">
          {{ t('artifacts.newArtifact') }}
        </UiCreateButton>
      </template>
    </UiPageHeader>

    <template v-if="openedPlan">
      <div>
        <UiButton variant="quiet" size="sm" @press="back">{{ t('common.back') }}</UiButton>
      </div>
      <PlanArtifact
        :key="openedPlan.item.id"
        :item="openedPlan.item"
        :proposal="openedPlan.proposal"
        :state="openedPlan.state"
        :stages="openedPlan.stages"
        @removed="back"
      />
    </template>

    <template v-else-if="viewingDocument">
      <div>
        <UiButton variant="quiet" size="sm" @press="back">{{ t('common.back') }}</UiButton>
      </div>
      <ArtifactDocumentView
        v-if="openedDocument"
        :document="openedDocument"
        :kind-label="kindLabelOf(openedDocument.kind)"
        @edit="openEdit"
        @removed="back"
      />
      <p v-else-if="artifacts.opening" class="text-small text-muted">{{ t('artifacts.opening') }}</p>
    </template>

    <template v-else>
      <div class="flex flex-wrap items-center gap-3">
        <UiSegmented v-model="filter" :options="filterOptions" :label="t('artifacts.filterLabel')" wrap />
        <div class="ml-auto flex min-w-0 flex-wrap items-center gap-2">
          <div class="relative w-64 max-w-full">
            <input
              v-model="view.query"
              type="text"
              :class="SEARCH_CLASSES"
              :aria-label="t('artifacts.searchLabel')"
              :placeholder="t('artifacts.searchPlaceholder')"
              data-testid="artifacts-search"
            />
            <button v-if="view.query" type="button" :class="SEARCH_CLEAR_CLASSES" :aria-label="t('artifacts.searchClear')" @click="view.query = ''">×</button>
          </div>
          <UiSelect v-model="stateModel" :options="stateOptions" :label="t('artifacts.stateFilterLabel')" data-testid="artifacts-state" />
          <UiSegmented v-model="view.layout" :options="viewLayoutOptions" :label="t('artifacts.layoutLabel')" />
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-2" data-testid="artifact-groups-bar">
        <span class="text-caption font-medium text-muted">{{ t('artifacts.groups.label') }}</span>
        <button
          type="button"
          class="cursor-pointer rounded-full border px-2.5 py-0.5 text-small transition-colors"
          :class="groupFilter === ALL_GROUPS_FILTER ? 'border-accent bg-accent-soft text-accent font-medium' : 'border-line bg-surface text-muted hover:text-ink'"
          @click="groupFilter = ALL_GROUPS_FILTER"
        >
          {{ t('artifacts.groups.all') }}
        </button>
        <button
          v-for="group in artifacts.groups"
          :key="group.id"
          type="button"
          class="cursor-pointer rounded-full border px-2.5 py-0.5 text-small transition-colors"
          :class="groupFilter === group.id ? 'border-accent bg-accent-soft text-accent font-medium' : 'border-line bg-surface text-muted hover:text-ink'"
          :title="group.description || group.id"
          :data-testid="`artifact-group-chip-${group.id}`"
          @click="groupFilter = group.id"
        >
          {{ group.name }}
          <span class="ml-1 text-tiny opacity-75">{{ groupDocumentCount(group.id) }}</span>
        </button>
        <button
          v-if="artifacts.groups.length > 0"
          type="button"
          class="cursor-pointer rounded-full border px-2.5 py-0.5 text-small transition-colors"
          :class="groupFilter === UNGROUPED_FILTER ? 'border-accent bg-accent-soft text-accent font-medium' : 'border-line bg-surface text-muted hover:text-ink'"
          @click="groupFilter = UNGROUPED_FILTER"
        >
          {{ t('artifacts.groups.ungrouped') }}
          <span class="ml-1 text-tiny opacity-75">{{ ungroupedCount }}</span>
        </button>

        <template v-if="activeCustomGroup">
          <form v-if="renamingGroupId === activeCustomGroup.id" class="flex items-center gap-1.5" @submit.prevent="submitRenameGroup">
            <input
              v-model="renameGroupName"
              type="text"
              class="h-7 w-40 rounded-md border border-line bg-surface px-2 text-small text-ink"
              :placeholder="t('artifacts.groups.namePlaceholder')"
              @keydown.esc.stop="renamingGroupId = null"
            />
            <UiButton variant="quiet" size="sm" type="submit" :disabled="!renameGroupName.trim() || artifacts.saving">{{ t('common.save') }}</UiButton>
            <UiButton variant="quiet" size="sm" @press="renamingGroupId = null">{{ t('common.cancel') }}</UiButton>
          </form>
          <template v-else>
            <UiButton variant="quiet" size="sm" @press="startRenameGroup">{{ t('artifacts.groups.rename') }}</UiButton>
            <UiButton variant="quiet" size="sm" :disabled="artifacts.saving" @press="removeActiveGroup">{{ t('artifacts.groups.delete') }}</UiButton>
          </template>
        </template>

        <form v-if="creatingGroup" class="flex items-center gap-1.5" @submit.prevent="submitCreateGroup">
          <input
            v-model="newGroupName"
            type="text"
            class="h-7 w-44 rounded-md border border-line bg-surface px-2 text-small text-ink"
            :placeholder="t('artifacts.groups.namePlaceholder')"
            data-testid="artifact-group-new-input"
            @keydown.esc.stop="creatingGroup = false; newGroupName = ''"
          />
          <UiButton variant="quiet" size="sm" type="submit" :disabled="!newGroupName.trim() || artifacts.saving">{{ t('common.create') }}</UiButton>
          <UiButton variant="quiet" size="sm" @press="creatingGroup = false; newGroupName = ''">{{ t('common.cancel') }}</UiButton>
        </form>
        <UiButton
          v-else
          variant="quiet"
          size="sm"
          :disabled="!projectsStore.selected || artifacts.saving"
          data-testid="artifact-group-new"
          @press="creatingGroup = true"
        >
          {{ t('artifacts.groups.new') }}
        </UiButton>
      </div>

      <div :class="AREA_CLASSES">
        <div aria-hidden="true" :class="DOT_GRID_CLASSES" />
        <div v-if="groups.length || archivedEntries.length" :class="GROUPS_CLASSES">
          <section v-for="group in groups" :key="group.id" class="flex flex-col gap-2" :aria-label="groupLabel(group.id)" :data-testid="`artifacts-group-${group.id}`">
            <button
              v-if="group.id === CLOSED_GROUP"
              type="button"
              :class="GROUP_TOGGLE_CLASSES"
              :aria-expanded="groupOpen(group.id)"
              :aria-controls="`artifacts-group-body-${group.id}`"
              :disabled="filtering"
              @click="view.doneOpen = !view.doneOpen"
            >
              <span aria-hidden="true">{{ groupOpen(group.id) ? '▾' : '▸' }}</span>
              {{ groupLabel(group.id) }}
              <span :class="GROUP_COUNT_CLASSES">{{ group.entries.length }}</span>
            </button>
            <h3 v-else-if="showGroupTitles" :class="GROUP_TITLE_CLASSES">
              {{ groupLabel(group.id) }}
              <span :class="GROUP_COUNT_CLASSES">{{ group.entries.length }}</span>
            </h3>
            <div v-show="groupOpen(group.id)" :id="`artifacts-group-body-${group.id}`">
              <div v-if="view.layout === 'lista'" :class="LIST_CLASSES">
                <ArtifactListRow
                  v-for="entry in group.entries"
                  :key="entry.key"
                  :id="entry.id"
                  :title="entry.title"
                  :kind-label="kindOf(entry)"
                  :chip="chipOf(entry)"
                  :progress="progressOf(entry)"
                  :updated-at="entry.updatedAt"
                  @open="openEntry(entry)"
                  @contextmenu.prevent="openContextMenu($event, entry)"
                />
              </div>
              <div v-else :class="GRID_CLASSES">
                <template v-for="entry in group.entries" :key="entry.key">
                  <PlanCard
                    v-if="entry.plan"
                    :item="entry.plan.item"
                    :proposal="entry.plan.proposal"
                    :state="entry.plan.state"
                    :stages="entry.plan.stages"
                    :criteria-progress="artifacts.progress[planArtifactId(entry.plan.item.id)]"
                    @open="openEntry(entry)"
                    @contextmenu.prevent="openContextMenu($event, entry)"
                  />
                  <ArtifactCard
                    v-else-if="entry.document"
                    :summary="entry.document"
                    :kind-label="kindLabelOf(entry.document.kind)"
                    :progress="artifacts.progress[entry.document.id]"
                    @open="openEntry(entry)"
                    @contextmenu.prevent="openContextMenu($event, entry)"
                  />
                </template>
              </div>
            </div>
          </section>

          <section v-if="archivedEntries.length" class="flex flex-col gap-2" data-testid="artifacts-group-archived">
            <button
              type="button"
              :class="GROUP_TOGGLE_CLASSES"
              :aria-expanded="showArchived"
              @click="showArchived = !showArchived"
            >
              <span aria-hidden="true">{{ showArchived ? '▾' : '▸' }}</span>
              {{ t('artifacts.archivedSection') }}
              <span :class="GROUP_COUNT_CLASSES">{{ archivedEntries.length }}</span>
            </button>
            <div v-show="showArchived">
              <div v-if="view.layout === 'lista'" :class="LIST_CLASSES">
                <ArtifactListRow
                  v-for="entry in archivedEntries"
                  :key="entry.key"
                  :id="entry.id"
                  :title="entry.title"
                  :kind-label="kindOf(entry)"
                  :chip="chipOf(entry)"
                  :progress="progressOf(entry)"
                  :updated-at="entry.updatedAt"
                  @open="openEntry(entry)"
                  @contextmenu.prevent="openContextMenu($event, entry)"
                />
              </div>
              <div v-else :class="GRID_CLASSES">
                <template v-for="entry in archivedEntries" :key="entry.key">
                  <PlanCard
                    v-if="entry.plan"
                    :item="entry.plan.item"
                    :proposal="entry.plan.proposal"
                    :state="entry.plan.state"
                    :stages="entry.plan.stages"
                    :criteria-progress="artifacts.progress[planArtifactId(entry.plan.item.id)]"
                    @open="openEntry(entry)"
                    @contextmenu.prevent="openContextMenu($event, entry)"
                  />
                  <ArtifactCard
                    v-else-if="entry.document"
                    :summary="entry.document"
                    :kind-label="kindLabelOf(entry.document.kind)"
                    :progress="artifacts.progress[entry.document.id]"
                    @open="openEntry(entry)"
                    @contextmenu.prevent="openContextMenu($event, entry)"
                  />
                </template>
              </div>
            </div>
          </section>
        </div>
        <div v-else :class="EMPTY_AREA_CLASSES">
          <UiSkeleton v-if="artifacts.loading && total === 0" type="list-item-two-line" :count="4" class="w-full max-w-2xl" />
          <UiEmpty v-else-if="total === 0" :title="t('artifacts.emptyTitle')" />
          <UiEmpty v-else :title="t('artifacts.nothingFound')">
            <template #action>
              <UiButton variant="quiet" size="sm" data-testid="artifacts-clear-filters" @press="clearFilters">{{ t('artifacts.clearFilters') }}</UiButton>
            </template>
          </UiEmpty>
        </div>
      </div>
    </template>

    <ArtifactEditorDialog
      v-if="editor"
      :document="editor.document"
      @close="editor = null"
      @saved="saved"
    />
    <PlanImportDialog v-if="importing" @close="importing = false" @done="imported" @done-document="importedDocument" />
    <ArtifactContextMenu
      v-if="contextMenu"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :can-edit="Boolean(contextMenu.entry.document)"
      :archived="Boolean(contextMenu.entry.archivedAt)"
      @close="closeContextMenu"
      @open="contextOpen"
      @copy-mention="contextCopyMention"
      @edit="contextEdit"
      @export="contextExport"
      @archive="contextArchive"
      @delete="contextDelete"
    />
  </section>
</template>
