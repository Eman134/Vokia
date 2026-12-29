<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import MarkdownText from '../team/MarkdownText.vue'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { useRestoreFocus } from '../../ui/useRestoreFocus'
import ContextGraphCanvas from './ContextGraphCanvas.vue'
import GraphClusterMembers from './GraphClusterMembers.vue'
import GraphCompactionBar from './GraphCompactionBar.vue'
import MemoryEvidenceNotice from './MemoryEvidenceNotice.vue'
import { useLearningSuggestions } from './useLearningSuggestions'
import {
  getContextGraph,
  memoryGraphQuery,
  memoryGraphSave,
  staleEvidenceByNode,
  type ContextGraphEdge,
  type ContextGraphNode,
  type ContextGraphOptimization,
  type GraphCompaction,
  type MemoryEvidenceReport,
  type ProjectMemory,
} from './learningApi'

const props = defineProps<{
  open: boolean
  projectId: number | null | undefined
  title: string
  query: string
  contextText: string
  cardId?: string
  agent?: string
  metaSummary?: string
}>()

const emit = defineEmits<{
  close: []
}>()

const { t } = useI18n()
useRestoreFocus(() => props.open)
const learning = useLearningSuggestions()

const loading = ref(false)
const error = ref<string | null>(null)
const nodes = ref<ContextGraphNode[]>([])
const edges = ref<ContextGraphEdge[]>([])
const memories = ref<ProjectMemory[]>([])
const optimizations = ref<ContextGraphOptimization[]>([])
const compaction = ref<GraphCompaction | undefined>(undefined)
const evidence = ref<MemoryEvidenceReport[]>([])
const staleEvidence = computed(() => staleEvidenceByNode(evidence.value))
const staleNodeIds = computed(() => new Set(staleEvidence.value.keys()))
const showAll = ref(false)
const selectedNodeId = ref<string | null>(null)

const draftFact = ref('')
const draftCategory = ref<'decisao' | 'macro' | 'mapa-arquivos' | 'arquivo'>('decisao')
const draftKeywords = ref('')
const draftFiles = ref('')
const saving = ref(false)
const saveFeedback = ref<string | null>(null)

const selectedNode = computed(() => nodes.value.find((n) => n.id === selectedNodeId.value) ?? null)

async function load(): Promise<void> {
  if (!props.open || props.projectId == null) return
  loading.value = true
  error.value = null
  saveFeedback.value = null
  selectedNodeId.value = null
  const cleanText = props.contextText.replace(/\s+/g, ' ').trim()
  draftFact.value = cleanText.length > 220 ? `${cleanText.slice(0, 217)}…` : cleanText
  try {
    const q = props.query.trim()
    const res = await memoryGraphQuery(props.projectId, q, 20, !showAll.value)
    if (res.nodes.length === 0 && q !== '') {
      const full = await getContextGraph(props.projectId, !showAll.value)
      nodes.value = full.nodes
      edges.value = full.edges
      optimizations.value = full.optimizations
      compaction.value = full.compaction
      evidence.value = full.evidence ?? []
    } else {
      nodes.value = res.nodes
      edges.value = res.edges
      optimizations.value = res.optimizations
      compaction.value = res.compaction
      evidence.value = res.evidence
    }
    memories.value = res.memories
  } catch (err) {
    error.value = t('memory.graphModal.loadError', { error: String(err) })
  } finally {
    loading.value = false
  }
}

async function saveToGraph(): Promise<void> {
  if (props.projectId == null || !draftFact.value.trim()) return
  saving.value = true
  saveFeedback.value = null
  try {
    const keywords = draftKeywords.value
      .split(',')
      .map((k) => k.trim().toLowerCase())
      .filter((k) => k.length >= 3)
    const files = draftFiles.value
      .split(',')
      .map((f) => f.trim())
      .filter((f) => f.length > 0)
    await memoryGraphSave({
      projectId: props.projectId,
      fact: draftFact.value.trim(),
      category: draftCategory.value,
      keywords,
      files: files.length > 0 ? files : undefined,
      cardId: props.cardId,
      author: props.agent ?? t('backlog.origin.usuario').toLowerCase(),
    })
    saveFeedback.value = t('memory.graphModal.savedFeedback')
    draftKeywords.value = ''
    draftFiles.value = ''
    await learning.load(props.projectId)
    await load()
  } catch (err) {
    saveFeedback.value = t('memory.graphModal.saveError', { error: String(err) })
  } finally {
    saving.value = false
  }
}

function onKeyDown(e: KeyboardEvent): void {
  if (props.open && e.key === 'Escape') {
    emit('close')
  }
}

watch(
  () => [props.open, props.projectId, props.query, showAll.value],
  () => {
    if (props.open) void load()
  },
  { immediate: true },
)

onMounted(() => window.addEventListener('keydown', onKeyDown))
onUnmounted(() => window.removeEventListener('keydown', onKeyDown))
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4"
      role="dialog"
      aria-modal="true"
      @click.self="emit('close')"
    >
      <section class="flex max-h-[88vh] w-full max-w-4xl flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper">
        <header class="flex items-center justify-between gap-3 border-b border-line px-5 py-3.5">
          <div class="min-w-0">
            <h2 class="truncate text-control font-bold text-ink">{{ title }}</h2>
            <p v-if="metaSummary" class="truncate text-meta text-muted">{{ metaSummary }}</p>
          </div>
          <UiCloseButton @press="emit('close')" />
        </header>

        <div class="flex flex-1 flex-col gap-4 overflow-y-auto p-5">
          <p v-if="error" class="text-caption text-danger">{{ error }}</p>

          <div class="rounded-md border border-line bg-surface-2">
            <div class="flex items-center justify-between gap-2 border-b border-line px-3.5 py-2 text-meta text-muted">
              <span>{{ t('memory.graphModal.relatedGraph', { nodes: nodes.length, edges: edges.length }) }}</span>
              <UiSkeleton v-if="loading" type="list-item-two-line" :count="2" />
            </div>
            <GraphCompactionBar v-model:show-all="showAll" :compaction="compaction" />
            <div v-if="nodes.length === 0 && !loading" class="p-4 text-caption text-muted">
              {{ t('memory.graphModal.emptyContext') }}
            </div>
            <ContextGraphCanvas
              v-else
              class="h-[340px] w-full"
              v-model:selected-node-id="selectedNodeId"
              :nodes="nodes"
              :edges="edges"
              :stale-node-ids="staleNodeIds"
            />
            <div v-if="selectedNode" class="flex items-start gap-2.5 border-t border-line bg-surface px-3.5 py-2.5 text-small text-ink">
              <span class="mt-0.5 shrink-0 rounded-sm bg-accent-soft px-1.5 py-0.5 text-tiny font-semibold text-accent">{{ selectedNode.kind }}</span>
              <GraphClusterMembers :compaction="compaction" :node-id="selectedNode.id" />
              <MemoryEvidenceNotice :stale="staleEvidence" :node-id="selectedNode.id" />
              <MarkdownText
                :text="selectedNode.subtitle ?? selectedNode.path ?? selectedNode.label"
                tasks
                class="min-w-0 flex-1 text-small!"
              />
            </div>
          </div>

          <div class="grid gap-4 md:grid-cols-2">
            <div class="flex min-w-0 flex-col gap-1.5 rounded-md border border-line p-3.5">
              <h3 class="text-label font-semibold text-ink">{{ t('memory.graphModal.fullContext') }}</h3>
              <MarkdownText
                :text="contextText || t('memory.graphModal.noTextContent')"
                tasks
                class="max-h-48 overflow-y-auto wrap-break-word text-small! text-ink"
              />
            </div>

            <div class="flex flex-col gap-2 rounded-md border border-line p-3.5">
              <h3 class="text-label font-semibold text-ink">{{ t('memory.graphModal.optimizeAndSave') }}</h3>
              <select
                v-model="draftCategory"
                class="rounded-sm border border-line bg-surface px-2 py-1 text-small text-ink"
              >
                <option value="decisao">{{ t('memory.graphModal.catDecision') }}</option>
                <option value="macro">{{ t('memory.graphModal.catMacro') }}</option>
                <option value="mapa-arquivos">{{ t('memory.graphModal.catFileMap') }}</option>
                <option value="arquivo">{{ t('memory.graphModal.catFile') }}</option>
              </select>
              <input
                v-if="draftCategory === 'arquivo' || draftCategory === 'mapa-arquivos'"
                v-model="draftFiles"
                type="text"
                class="w-full rounded-sm border border-line bg-surface px-2 py-1 font-mono text-small text-ink"
                :placeholder="t('memory.graphModal.filesPlaceholder')"
              />
              <input
                v-model="draftKeywords"
                type="text"
                class="w-full rounded-sm border border-line bg-surface px-2 py-1 text-small text-ink"
                :placeholder="t('memory.graphModal.keywordsPlaceholder')"
              />
              <textarea
                v-model="draftFact"
                rows="4"
                class="w-full rounded-sm border border-line bg-surface p-2 text-small text-ink"
                :placeholder="t('memory.graphModal.factPlaceholder')"
              />
              <div class="flex items-center justify-between gap-2">
                <span v-if="saveFeedback" class="text-tiny text-muted">{{ saveFeedback }}</span>
                <UiButton
                  variant="primary"
                  size="sm"
                  class="ml-auto"
                  :disabled="saving || !draftFact.trim() || projectId == null"
                  @press="saveToGraph"
                >
                  {{ saving ? t('common.saving') : t('memory.graphModal.saveButton') }}
                </UiButton>
              </div>
            </div>
          </div>

          <div v-if="memories.length > 0 || optimizations.length > 0" class="flex flex-col gap-2 rounded-md border border-line p-3.5">
            <h3 class="text-label font-semibold text-ink">{{ t('memory.graphModal.linkedHeading') }}</h3>
            <ul class="flex flex-col gap-2 text-small text-ink">
              <li
                v-for="mem in memories.slice(0, 5)"
                :key="mem.id"
                class="flex flex-col gap-1.5 rounded-sm border border-line/70 bg-surface-2 p-2.5"
              >
                <span class="self-start rounded-sm bg-surface px-1.5 py-0.5 font-mono text-tiny font-semibold text-muted">
                  {{ mem.wing ?? mem.source }}
                </span>
                <MarkdownText :text="mem.fact" tasks class="min-w-0 text-small!" />
              </li>
              <li
                v-for="opt in optimizations.slice(0, 3)"
                :key="opt.id"
                class="flex flex-col gap-1.5 rounded-sm border border-line/70 bg-surface-2 p-2.5"
              >
                <span class="self-start rounded-sm bg-accent-soft px-1.5 py-0.5 font-mono text-tiny font-semibold text-accent">
                  {{ opt.badge }}
                </span>
                <MarkdownText :text="opt.message" tasks class="min-w-0 text-small!" />
              </li>
            </ul>
          </div>
        </div>
      </section>
    </div>
  </Teleport>
</template>
