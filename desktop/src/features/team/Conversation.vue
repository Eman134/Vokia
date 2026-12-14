<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { CheckCheck, Sparkles, X } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { useNavigation, type PendingMessageTarget } from '../../shell/useNavigation'
import type { TurnActivity } from './events'
import { useQueueItems } from './useQueueItems'
import QueuedEntry from './QueuedEntry.vue'
import { agentName } from './agents'
import { ALL_SCREEN, ALL_SCREEN_LABEL, type FeedEntry, type TimelineItem } from './timeline'
import { useVirtualTimeline } from './useVirtualTimeline'
import { useFeed } from './useFeed'
import type { AgentProfile } from './teamApi'
import {
  filterPendingAgentsForScreen,
  formatPendingStatusLabel,
  groupPendingAgentsByState,
  isOriginInScreen,
  isPendingState,
  type PendingAgentEntry,
} from './pendingAgents'
import MessageEntry from './MessageEntry.vue'
import TaskRunCard from './taskCard/TaskRunCard.vue'
import TaskRunMini from './taskCard/TaskRunMini.vue'
import TaskProgressTimeline from './TaskProgressTimeline.vue'
import { ENDED_PHASES, type LinkedArtifact } from './taskCard/taskCardApi'
import { currentStage } from './taskCard/taskRunView'
import { useTaskCards } from './taskCard/useTaskCards'
import ArtifactLightbox from '../artifacts/preview/ArtifactLightbox.vue'
import ArtifactMiniPreview from '../artifacts/preview/ArtifactMiniPreview.vue'
import AutoPermissionGroup from './AutoPermissionGroup.vue'
import PermissionRow from './PermissionRow.vue'
import DecisionCard from '../decisions/DecisionCard.vue'
import { useDecisions } from '../decisions/useDecisions'
import MemorySuggestionCard from './MemorySuggestionCard.vue'
import { useLearningSuggestions } from '../memory/useLearningSuggestions'
import AgentPortrait from './AgentPortrait.vue'
import { PORTRAIT_SIZES } from './portraitArt'
import { useRoster } from './useRoster'
import { useChannels } from '../channels/useChannels'
import { useThreads } from './useThreads'
import { composerDraftKey, useConversationDrafts } from './useConversationDrafts'
import { GENERAL_CHANNEL_NAME, LOGS_CHANNEL_NAME, TRIAGE_CHANNEL_NAME } from '../channels/channelRouting'
import { useBacklog } from '../backlog/useBacklog'
import { COLUMN_LABEL, type BacklogColumn } from '../backlog/backlogTypes'
import VokiaMascot from '../brand/VokiaMascot.vue'
import { useProjects } from '../projects/useProjects'
import { useGraphScan } from '../memory/useGraphScan'
import UiButton from '../../ui/UiButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import { useFollowEnd } from '../../ui/useFollowEnd'
import ConversationComposer from './ConversationComposer.vue'
import LogsChannelPanel, { type LogFilter } from './LogsChannelPanel.vue'
import LogsFilterBar from './LogsFilterBar.vue'
import TriageChannelPanel from './TriageChannelPanel.vue'
import { useLogs } from './useLogs'
import AgentThinking from '../console/AgentThinking.vue'
import { useConsole } from '../console/useConsole'
import { useTurnPlans } from './useTurnPlans'

const STATUS_GROUP_LIST_CLASSES = 'mt-3 flex w-full min-w-0 flex-col gap-3'
const LIVE_BLOCK_CLASSES = 'flex min-w-0 items-start gap-2'
const STATUS_GROUP_CLASSES = 'flex items-start gap-2.5'
const STATUS_PORTRAITS_CLASSES = 'flex shrink-0 items-center gap-1.5'
const STATUS_DOT_CLASSES = 'absolute -right-0.5 -bottom-0.5 size-2 rounded-full bg-accent motion-reduce:animate-none animate-pulse'
const PANEL_CLASSES =
  'flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper min-h-[20rem] md:min-h-0 lg:flex-[1_1_420px]'
// Altura fixa: conversa de agente (retrato, nome e papel) e canal ocupam o mesmo cabeçalho.
const HEADER_CLASSES = 'flex h-9.5 shrink-0 items-center justify-between gap-2.5 border-b border-line px-2.5 md:h-10.5 md:gap-3.5 md:px-3.5'
// overflow-anchor desligado: useVirtualTimeline já compensa o scroll e o ancoramento do navegador duplicaria o ajuste.
const BODY_CLASSES = `[overflow-anchor:none] flex min-h-0 flex-1 flex-col overflow-y-auto px-2 py-1.5 sm:px-3 md:px-4 md:py-2 ${HIDDEN_SCROLLBAR_CLASSES}`
const CLEAR_BUTTON_CLASSES = `flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted transition-colors hover:bg-surface-2 hover:text-ink ${INK_FOCUS_CLASSES}`
const CLEAR_POPUP_CLASSES =
  'absolute right-0 top-full z-30 mt-1.5 flex w-64 flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-paper'
const HIGHLIGHT_MESSAGE_CLASSES = 'rounded-md bg-accent-soft/70 ring-1 ring-accent transition-colors'
const HIGHLIGHT_DURATION_MS = 2200

const { t } = useI18n()

function triageRole(count: number): string {
  if (count === 0) return t('team.triageNone')
  return t('team.triageCount', { count })
}

const feed = useFeed()
const decisions = useDecisions()
const learningSuggestions = useLearningSuggestions()
// Consentimento para serviço externo também aparece no fio da conversa, onde o agente pediu.
const consentCards = computed(() => decisions.cards.filter((card) => card.kind === 'consentimento'))
const logs = useLogs()
const logsFilter = ref<LogFilter>('all')
const navigation = useNavigation()

const roster = useRoster()
const channels = useChannels()
const consoleStore = useConsole()
const turnPlans = useTurnPlans()
const queueItems = useQueueItems()

function channelName(target: number | typeof GENERAL_CHANNEL_NAME): string | null {
  if (target === GENERAL_CHANNEL_NAME) {
    return GENERAL_CHANNEL_NAME
  }
  return channels.findById(target)?.name ?? null
}

const activeCustomChannel = computed(() => {
  const screen = feed.screen
  if (screen.kind !== 'channel') return null
  if (screen.channel === GENERAL_CHANNEL_NAME) return null
  const found = channels.findById(screen.channel)
  if (!found || found.name === GENERAL_CHANNEL_NAME || found.name === TRIAGE_CHANNEL_NAME || found.name === LOGS_CHANNEL_NAME) {
    return null
  }
  return found
})
const channelParticipants = computed(() => activeCustomChannel.value?.members ?? [])

const threads = useThreads()
const draftsStore = useConversationDrafts()
const backlog = useBacklog()

const emptySuggestions = computed(() => [
  {
    id: 'create-card',
    title: t('team.emptySuggestions.createCardTitle'),
    prompt: t('team.emptySuggestions.createCardPrompt'),
    icon: 'M3 4h10M3 8h7M3 12h5M12 10v4M10 12h4',
  },
  {
    id: 'create-agent',
    title: t('team.emptySuggestions.createAgentTitle'),
    prompt: t('team.emptySuggestions.createAgentPrompt'),
    icon: 'M8 7.5a2.5 2.5 0 100-5 2.5 2.5 0 000 5zM3 14c0-2.5 2.2-4 5-4s5 1.5 5 4',
  },
  {
    id: 'create-team',
    title: t('team.emptySuggestions.createTeamTitle'),
    prompt: t('team.emptySuggestions.createTeamPrompt'),
    icon: 'M5.5 7a2 2 0 100-4 2 2 0 000 4zM10.5 7a2 2 0 100-4 2 2 0 000 4zM2 13.5c0-2 1.5-3.2 3.5-3.2s3.5 1.2 3.5 3.2M9.5 10.5c1.7.3 3 1.4 3 3',
  },
  {
    id: 'analyze-project',
    title: t('team.emptySuggestions.analyzeProjectTitle'),
    prompt: t('team.emptySuggestions.analyzeProjectPrompt'),
    icon: 'M7 12a5 5 0 100-10 5 5 0 000 10zM10.8 10.8L14 14',
  },
])

function applyEmptySuggestion(prompt: string): void {
  const key = composerDraftKey('conversation', projectsStore.selected?.id, feed.screen)
  draftsStore.setText(key, prompt)
  void nextTick(() => {
    const input = document.querySelector<HTMLTextAreaElement>('textarea')
    if (input) {
      input.focus()
      input.setSelectionRange(prompt.length, prompt.length)
    }
  })
}
const projectsStore = useProjects()
const taskCards = useTaskCards()
const graphScan = useGraphScan()
const activeThread = computed(() => (feed.screen.kind === 'thread' ? threads.find(feed.screen.itemId) : undefined))

const activeSubthread = computed(() => {
  const current = feed.screen
  if (current.kind !== 'thread' || !current.subItemId) return undefined
  return activeThread.value?.subthreads.find((sub) => sub.itemId === current.subItemId)
})
const activeThreadTarget = computed(() => activeSubthread.value ?? activeThread.value)
const activeThreadItemId = computed(() =>
  feed.screen.kind === 'thread' ? (feed.screen.subItemId ?? feed.screen.itemId) : undefined,
)
const threadFiltersExpanded = ref(false)
const hasThreadFilters = computed(
  () =>
    feed.screen.kind === 'thread' &&
    Boolean(activeThread.value) &&
    ((activeThread.value?.participants.length ?? 0) > 0 || (activeThread.value?.subthreads.length ?? 0) > 0),
)
const hasActiveThreadFilter = computed(
  () => feed.screen.kind === 'thread' && (feed.screen.agent !== undefined || feed.screen.subItemId !== undefined),
)
const threadRootId = computed(() => (feed.screen.kind === 'thread' ? feed.screen.itemId : undefined))
const threadRunCards = computed(() =>
  threadRootId.value ? taskCards.cardsOf(projectsStore.selected?.id ?? null, threadRootId.value) : [],
)
const runCardById = computed(() => new Map(threadRunCards.value.map((card) => [card.execution.id, card])))
const latestRunCard = computed(() => threadRunCards.value.at(-1))
const liveRunCard = computed(() => {
  const latest = latestRunCard.value
  return latest && !ENDED_PHASES.has(latest.phase) ? latest : undefined
})
const liveRunCardEl = ref<HTMLElement | null>(null)
const lightboxArtifact = ref<LinkedArtifact | null>(null)
function cardMatchesCurrentScreen(card: {
  kind: string
  itemId: string | null
  channelId: number | null
  agent: string
}): boolean {
  const screen = feed.screen
  if (screen.kind === 'logs') return false
  if (card.kind === 'consentimento') return true
  if (card.itemId !== null) {
    if (screen.kind !== 'thread') return false
    const rootId = threadRootId.value
    if (!rootId || liveRunCard.value) return false
    return card.itemId === rootId || card.itemId.startsWith(`plano-${rootId}.`)
  }
  if (card.channelId !== null) {
    return screen.kind === 'channel' && screen.channel === card.channelId
  }
  if (screen.kind === 'agent') {
    return card.agent === screen.agent
  }
  if (screen.kind === 'copy') {
    return card.agent === screen.baseAgent
  }
  return false
}

// Decisões pertencentes exatamente à conversa atual (thread do card, canal específico ou chat direto com o agente).
const screenDecisionCards = computed(() =>
  decisions.cards.filter((card) => card.kind !== 'consentimento' && cardMatchesCurrentScreen(card)),
)
const screenResolvedDecisions = computed(() =>
  decisions.resolved.filter((entry) => entry.card && cardMatchesCurrentScreen(entry.card)),
)
const visibleMemorySuggestions = computed(() => {
  if (feed.screen.kind === 'logs' || projectsStore.selected === null) return []
  const screen = feed.screen
  return learningSuggestions.pendingSuggestions.filter((item) => {
    if (learningSuggestions.snoozedIds.has(item.id)) return false
    if (screen.kind === 'agent') {
      return !item.sourceAgent || item.sourceAgent === screen.agent
    }
    if (screen.kind === 'copy') {
      return !item.sourceAgent || item.sourceAgent === screen.baseAgent
    }
    if (screen.kind === 'thread') {
      const targetId = screen.subItemId ?? screen.itemId
      return !item.sourceCardId || item.sourceCardId === targetId
    }
    return true
  })
})

watch(
  [threadRootId, () => projectsStore.selected?.id],
  ([itemId, projectId]) => {
    if (itemId && projectId !== undefined) void taskCards.load(projectId, itemId)
  },
  { immediate: true },
)

function bindRunCard(executionId: number, element: unknown): void {
  if (executionId !== liveRunCard.value?.execution.id) return
  liveRunCardEl.value = element instanceof HTMLElement ? element : null
}

const effectiveThreadColumn = computed<BacklogColumn | undefined>(() => {
  if (feed.screen.kind !== 'thread') return undefined
  const raw = activeThreadTarget.value?.column
  if (!raw) return undefined
  // Mantém o cabeçalho coerente com o card vivo quando ainda há etapa pendente.
  if (raw === 'In review' && liveRunCard.value && currentStage(liveRunCard.value)) {
    return 'In progress'
  }
  return raw
})

const screenLabel = computed(() => {
  if (feed.screen.kind === 'agent') {
    return agentName(feed.screen.agent)
  }
  if (feed.screen.kind === 'copy') {
    return `${agentName(feed.screen.baseAgent)} ${feed.screen.number}`
  }
  if (feed.screen.kind === 'channel') {
    const name = channelName(feed.screen.channel)
    return name === null ? ALL_SCREEN_LABEL : `#${name}`
  }
  if (feed.screen.kind === 'thread') {
    return activeSubthread.value?.title ?? activeThread.value?.title ?? 'Thread'
  }
  if (feed.screen.kind === 'triage') {
    return `#${TRIAGE_CHANNEL_NAME}`
  }
  if (feed.screen.kind === 'logs') {
    return `#${LOGS_CHANNEL_NAME}`
  }
  return ALL_SCREEN_LABEL
})
const screenRole = computed(() => {
  if (feed.screen.kind === 'agent') return roster.profileOf(feed.screen.agent)?.role ?? ''
  if (feed.screen.kind === 'copy') {
    if (feed.screen.itemId) {
      return feed.screen.itemTitle ? `${feed.screen.itemId} · ${feed.screen.itemTitle}` : feed.screen.itemId
    }
    return roster.profileOf(feed.screen.baseAgent)?.role ?? ''
  }
  if (feed.screen.kind === 'thread') {
    const col = effectiveThreadColumn.value ? COLUMN_LABEL[effectiveThreadColumn.value] : ''
    return feed.screen.agent ? `${col} · ${agentName(feed.screen.agent)}` : col
  }
  if (feed.screen.kind === 'triage') return triageRole(backlog.triagingIds.size)
  if (feed.screen.kind === 'logs') return t('team.logsSubtitle')
  return ''
})

const scopedPendingAgents = computed<AgentProfile[]>(() => {
  if (feed.screen.kind === 'copy') {
    const { copyId, baseAgent } = feed.screen
    if (!isPendingState(feed.stateOf(copyId))) return []
    const base = roster.profileOf(baseAgent)
    const fallback: AgentProfile = {
      id: copyId,
      name: screenLabel.value,
      role: screenRole.value,
      avatar: base?.avatar ?? baseAgent,
      cli: base?.cli ?? '',
      model: base?.model ?? '',
      command: base?.command ?? '',
      builtin: base?.builtin ?? false,
      extraInstructions: base?.extraInstructions ?? '',
      followDefaultLlm: base?.followDefaultLlm ?? true,
      fallback: base?.fallback ?? [],
    }
    return [base ? { ...base, id: copyId, name: screenLabel.value, role: screenRole.value } : fallback]
  }
  return filterPendingAgentsForScreen(feed.pendingAgents, feed.screen, {
    channels: channels.allChannels,
    thread: activeThread.value,
    agentItems: feed.stateItem,
    agentChannels: feed.stateChannel,
    triagingIds: backlog.triagingIds,
  })
})
const pendingGroups = computed(() =>
  groupPendingAgentsByState(scopedPendingAgents.value, feed.states, feed.stateSince),
)
const scopedLiveRuns = computed(() =>
  pendingGroups.value
    .flatMap((group) => group.entries)
    .map((entry) => ({ entry, activity: feed.liveActivityOf(entry.agent.id, activeThreadItemId.value) }))
    .filter((item): item is { entry: PendingAgentEntry; activity: TurnActivity } => item.activity !== undefined),
)
const quietGroups = computed(() => {
  const liveIds = new Set(scopedLiveRuns.value.map((run) => run.entry.agent.id))
  return pendingGroups.value
    .map((group) => ({ ...group, entries: group.entries.filter((entry) => !liveIds.has(entry.agent.id)) }))
    .filter((group) => group.entries.length > 0)
})

const canSettleThread = computed(
  () => feed.screen.kind === 'thread' && activeThread.value !== undefined && activeThread.value.column !== 'Done',
)
function settleActiveThread(): void {
  if (!activeThread.value) return
  backlog.moveTo(activeThread.value.itemId, 'Done')
}

const recapDismissedForId = ref<string | null>(null)
const threadRecap = computed<{ from: string; text: string } | null>(() => {
  if (feed.screen.kind !== 'thread' || !activeThread.value) return null
  if (recapDismissedForId.value === activeThread.value.itemId) return null
  if (feed.timeline.length < 4) return null
  for (let i = feed.timeline.length - 1; i >= 0; i -= 1) {
    const item = feed.timeline[i]
    const msg =
      item.type === 'entry' && item.entry.type === 'message'
        ? item.entry
        : item.type === 'group'
          ? item.messages.at(-1)
          : undefined
    if (!msg || msg.from === 'user') continue
    const clean = msg.text
      .replace(/```[\s\S]*?```/g, ' ')
      .replace(/[#>*_`]/g, '')
      .replace(/\s+/g, ' ')
      .trim()
    if (!clean) continue
    const capped = clean.length > 160 ? `${clean.slice(0, 157)}...` : clean
    return { from: agentName(msg.from), text: capped }
  }
  return null
})
const hasVisibleElements = computed(
  () =>
    feed.timeline.length > 0 ||
    screenPermissions.value.length > 0 ||
    scopedLiveRuns.value.length > 0 ||
    quietGroups.value.length > 0 ||
    (feed.screen.kind === 'triage' && backlog.triagingIds.size > 0) ||
    (feed.screen.kind === 'logs' && logs.items.length > 0),
)
const pendingLabel = computed(() => formatPendingStatusLabel(pendingGroups.value))
const screenPermissions = computed(() => feed.permissions.filter((permission) => isOriginInScreen(permission.channelId, feed.screen)))
const scroller = ref<HTMLElement | null>(null)
const timelineList = ref<HTMLElement | null>(null)
const { followingEnd, onScroll: onFollowScroll, followEnd, jumpToEnd } = useFollowEnd(scroller)
const JUMP_TO_END_ICON = 'M8 3.5v9M4 8.5L8 12.5 12 8.5'
const JUMP_TO_END_BUTTON_CLASSES = `absolute bottom-4 right-5 z-20 inline-flex size-9 cursor-pointer items-center justify-center rounded-full border border-line bg-surface text-ink shadow-paper transition-colors hover:border-graphite hover:bg-surface-2 ${INK_FOCUS_CLASSES}`
const LOAD_OLDER_BUTTON_CLASSES = `cursor-pointer rounded-full border border-line bg-surface px-3 py-1 text-small font-medium text-muted transition-colors duration-150 hover:bg-surface-2 hover:text-ink disabled:cursor-not-allowed disabled:opacity-60 motion-reduce:transition-none ${INK_FOCUS_CLASSES}`

function maybeAutoLoadOlder(): void {
  if (followingEnd.value || feed.screen.kind === 'logs') return
  if (!feed.currentHistoryHasMore || feed.currentHistoryLoading) return
  void handleLoadOlder()
}

const timelineItems = computed(() => feed.timeline)
const virtualTimeline = useVirtualTimeline(timelineItems, scroller, timelineList, followingEnd, {
  onNearTop: maybeAutoLoadOlder,
})

function handleScroll(): void {
  onFollowScroll()
  virtualTimeline.onScroll()
}

async function handleLoadOlder(): Promise<void> {
  if (feed.currentHistoryLoading || !feed.currentHistoryHasMore) return
  const el = scroller.value
  const prevHeight = el?.scrollHeight ?? 0
  const wasFollowingEnd = followingEnd.value
  await feed.loadOlderHistory()
  await nextTick()
  if (el && !wasFollowingEnd) {
    el.scrollTop += el.scrollHeight - prevHeight
  }
  virtualTimeline.syncScrollPosition()
}
const clearFailure = ref<string | null>(null)
const confirmingClear = ref(false)
const clearWrap = ref<HTMLElement | null>(null)
const highlightedMessageKey = ref<string | null>(null)
let highlightTimer: ReturnType<typeof setTimeout> | null = null

function messageKeyOf(entry: FeedEntry): string | undefined {
  if (entry.type !== 'message') return undefined
  return `${entry.time}:${entry.from}`
}

function timelineItemContainsKey(item: TimelineItem, key: string): boolean {
  if (item.type === 'entry') return messageKeyOf(item.entry) === key
  if (item.type === 'group') return item.messages.some((message) => messageKeyOf(message) === key)
  return false
}

function focusMessageTarget(target: PendingMessageTarget): boolean {
  const key = `${target.time}:${target.from}`
  if (target.itemId) {
    if (feed.screen.kind !== 'thread' || feed.screen.itemId !== target.itemId) {
      feed.showScreen({ kind: 'thread', itemId: target.itemId })
    }
  } else if (target.channelId != null) {
    if (feed.screen.kind !== 'channel' || feed.screen.channel !== target.channelId) {
      feed.showScreen({ kind: 'channel', channel: target.channelId })
    }
  } else if (feed.screen.kind !== 'channel' || feed.screen.channel !== GENERAL_CHANNEL_NAME) {
    feed.showScreen({ kind: 'channel', channel: GENERAL_CHANNEL_NAME })
  }

  const exists = feed.feed.some((entry) => entry.type === 'message' && messageKeyOf(entry) === key)
  if (!exists) return false

  void nextTick(async () => {
    let idx = feed.timeline.findIndex((item) => timelineItemContainsKey(item, key))
    if (idx === -1) {
      feed.showScreen(ALL_SCREEN)
      await nextTick()
      idx = feed.timeline.findIndex((item) => timelineItemContainsKey(item, key))
    }
    if (idx !== -1) {
      await virtualTimeline.scrollToIndex(idx, 'center')
    }
    const element = scroller.value?.querySelector<HTMLElement>(`[data-message-key="${CSS.escape(key)}"]`)
    element?.scrollIntoView({ behavior: 'smooth', block: 'center' })
  })

  highlightedMessageKey.value = key
  if (highlightTimer !== null) clearTimeout(highlightTimer)
  highlightTimer = setTimeout(() => {
    highlightedMessageKey.value = null
    highlightTimer = null
  }, HIGHLIGHT_DURATION_MS)
  return true
}

function tryConsumePendingMessage(): void {
  const target = navigation.pendingMessageTarget
  if (!target) return
  if (focusMessageTarget(target)) {
    navigation.takePendingMessageTarget()
  }
}

watch([() => navigation.pendingMessageTarget, () => feed.feed.length], tryConsumePendingMessage, {
  immediate: true,
})

function onClearKeydown(event: KeyboardEvent): void {
  if (confirmingClear.value && event.key === 'Escape' && !event.defaultPrevented) {
    event.preventDefault()
    confirmingClear.value = false
  }
}

function onClearPointerDown(event: PointerEvent): void {
  if (!confirmingClear.value) return
  if (event.target instanceof Node && !clearWrap.value?.contains(event.target)) {
    confirmingClear.value = false
  }
}

async function clearConversation(): Promise<void> {
  confirmingClear.value = false
  clearFailure.value = null
  try {
    await feed.clearFeed()
  } catch (error) {
    clearFailure.value = t('team.clearError', { error: String(error) })
  }
}

watch(
  [
    () => feed.feed.length,
    () => screenPermissions.value.length,
    () => scopedPendingAgents.value.map((agent) => agent.id).join(','),
    () => scopedLiveRuns.value.reduce((total, run) => total + run.activity.tools.length, 0),
    () => feed.screen,
    () =>
      scopedPendingAgents.value.reduce(
        (total, agent) =>
          total + (feed.stateOf(agent.id) === 'thinking' ? (consoleStore.entriesOf(agent.id).at(-1)?.seq ?? 0) : 0),
        0,
      ),
    () =>
      scopedPendingAgents.value
        .map((agent) => turnPlans.livePlanOf(agent.id, activeThreadItemId.value)?.updatedAt ?? 0)
        .join(','),
  ],
  followEnd,
)
onMounted(() => {
  followEnd()
  window.addEventListener('keydown', onClearKeydown)
  document.addEventListener('pointerdown', onClearPointerDown)
})
onUnmounted(() => {
  if (highlightTimer !== null) clearTimeout(highlightTimer)
  window.removeEventListener('keydown', onClearKeydown)
  document.removeEventListener('pointerdown', onClearPointerDown)
})
watch(
  () => feed.screen,
  () => {
    confirmingClear.value = false
    followingEnd.value = true
    void followEnd()
  },
)
</script>

<template>
  <section :class="PANEL_CLASSES">
    <header :class="HEADER_CLASSES">
      <div class="flex min-w-0 items-center gap-3">
        <AgentPortrait
          v-if="feed.screen.kind === 'agent' || feed.screen.kind === 'copy'"
          :who="feed.screen.kind === 'copy' ? feed.screen.baseAgent : feed.screen.agent"
          :size="PORTRAIT_SIZES.chat"
          live
          animated
        />
        <div
          v-else-if="channelParticipants.length > 0"
          class="flex shrink-0 items-center -space-x-1.5"
          :title="channelParticipants.map((id) => agentName(id)).join(', ')"
          data-testid="channel-participants-avatars"
        >
          <span
            v-for="member in channelParticipants"
            :key="member"
            class="inline-flex"
          >
            <AgentPortrait :who="member" :size="24" />
          </span>
        </div>
        <div class="flex min-w-0 items-baseline gap-2">
          <span class="truncate text-lead text-ink" data-testid="conversation-screen">{{ screenLabel }}</span>
          <span
            v-if="feed.screen.kind === 'thread' && activeThread?.isTriaging"
            data-testid="thread-triaging-badge"
            class="inline-flex shrink-0 items-center gap-1 rounded-sm bg-accent-soft px-1.5 py-0.5 text-tiny font-medium text-accent"
          >
            <span class="size-1.5 rounded-full bg-accent animate-pulse" aria-hidden="true" />
            {{ t('team.triagingBadge') }}
          </span>
          <span
            v-if="activeCustomChannel?.archivedAt"
            data-testid="channel-archived-badge"
            class="shrink-0 rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted"
          >
            {{ t('channels.archivedBadge') }}
          </span>
          <span v-if="screenRole" class="truncate text-caption text-muted">{{ screenRole }}</span>
        </div>
      </div>
      <div class="flex shrink-0 items-center gap-3">
        <button
          v-if="canSettleThread"
          type="button"
          data-testid="thread-settle-button"
          class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface-2 px-2 text-tiny font-medium text-ink transition-colors hover:bg-hover"
          :title="t('team.settleThreadHint')"
          @click="settleActiveThread"
        >
          <UiIcon :icon="CheckCheck" :size="13" class="text-ok" />
          <span>{{ t('team.settleThread') }}</span>
        </button>
        <button
          v-if="hasThreadFilters"
          type="button"
          :class="[CLEAR_BUTTON_CLASSES, 'relative', threadFiltersExpanded ? 'bg-surface-2 text-ink' : '']"
          :title="t('team.toggleThreadFilters')"
          :aria-label="t('team.toggleThreadFilters')"
          :aria-expanded="threadFiltersExpanded"
          data-testid="thread-filters-toggle"
          @click="threadFiltersExpanded = !threadFiltersExpanded"
        >
          <svg
            class="size-4"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.6"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
            <circle cx="9" cy="7" r="4" />
            <path d="M22 21v-2a4 4 0 0 0-3-3.87" />
            <path d="M16 3.13a4 4 0 0 1 0 7.75" />
          </svg>
          <span
            v-if="hasActiveThreadFilter"
            class="absolute right-1 top-1 size-1.5 rounded-full bg-accent"
            aria-hidden="true"
          />
        </button>
        <div v-if="feed.timeline.length > 0" ref="clearWrap" class="relative flex items-center">
          <button
            type="button"
            :class="CLEAR_BUTTON_CLASSES"
            :title="t('team.clearConversation')"
            :aria-label="t('team.clearConversation')"
            :aria-expanded="confirmingClear"
            data-testid="confirm-open"
            @click="confirmingClear = !confirmingClear"
          >
            <svg
              class="size-4"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M3 6h18" />
              <path d="M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2" />
              <path d="M19 6v13a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" />
              <path d="M10 11v6" />
              <path d="M14 11v6" />
            </svg>
          </button>
          <div
            v-if="confirmingClear"
            role="dialog"
            :aria-label="t('team.clearConversation')"
            :class="CLEAR_POPUP_CLASSES"
          >
            <div class="flex flex-col gap-0.5">
              <p class="text-caption font-semibold text-ink">{{ t('team.clearConversationTitle') }}</p>
              <p class="text-small text-muted">{{ t('team.clearConversationMessage') }}</p>
            </div>
            <div class="flex items-center justify-end gap-2">
              <UiButton variant="quiet" size="sm" data-testid="confirm-cancel" @press="confirmingClear = false">
                {{ t('common.cancel') }}
              </UiButton>
              <UiButton variant="danger" size="sm" data-testid="confirm-accept" @press="clearConversation">
                {{ t('team.clearAction') }}
              </UiButton>
            </div>
          </div>
        </div>
      </div>
    </header>
    <div
      v-if="graphScan.scanningProjectId !== null && graphScan.scanningProjectId === projectsStore.selected?.id"
      class="z-20 flex shrink-0 items-center gap-2.5 border-b border-line bg-surface-2 px-4 py-2 text-caption text-ink"
      role="status"
      data-testid="graph-scan-banner"
    >
      <span class="size-2 shrink-0 motion-safe:animate-pulse rounded-full bg-accent" aria-hidden="true" />
      <span class="min-w-0 flex-1 truncate">
        {{ t('team.graphScan.scanningPrefix') }}<strong>{{ graphScan.scanningProjectName }}</strong>{{ t('team.graphScan.scanningSuffix') }}
      </span>
    </div>
    <div
      v-else-if="graphScan.lastResult && graphScan.lastResult.projectId === projectsStore.selected?.id"
      class="z-20 flex shrink-0 items-center justify-between gap-2.5 border-b border-line bg-surface-2 px-4 py-2 text-caption text-ink"
      role="status"
      data-testid="graph-scan-done"
    >
      <span class="min-w-0 flex-1 truncate">{{ graphScan.lastResult.text }}</span>
      <div class="flex shrink-0 items-center gap-1.5">
        <UiButton variant="quiet" size="sm" @press="navigation.goTo('memoria')">{{ t('team.graphScan.viewMemory') }}</UiButton>
        <UiButton variant="quiet" size="sm" @press="graphScan.clearFeedback()">{{ t('common.close') }}</UiButton>
      </div>
    </div>
    <div
      v-if="threadRecap && activeThread"
      class="z-20 flex shrink-0 items-center gap-2 border-b border-line bg-surface px-4 py-1.5 text-small"
      data-testid="thread-auto-recap"
    >
      <UiIcon :icon="Sparkles" :size="13" class="shrink-0 text-accent" />
      <span class="shrink-0 font-medium text-ink">{{ t('team.recapLabel') }} · {{ threadRecap.from }}:</span>
      <span class="min-w-0 flex-1 truncate text-muted">{{ threadRecap.text }}</span>
      <button
        type="button"
        class="grid size-5 shrink-0 cursor-pointer place-items-center rounded-sm text-faint hover:bg-hover hover:text-ink"
        :aria-label="t('common.close')"
        @click="recapDismissedForId = activeThread.itemId"
      >
        <UiIcon :icon="X" :size="12" />
      </button>
    </div>
    <div
      v-if="feed.screen.kind === 'thread' && hasThreadFilters && threadFiltersExpanded && activeThread"
      class="z-20 flex shrink-0 flex-col gap-1.5 border-b border-line bg-surface px-4 py-2"
      :aria-label="t('team.threadPanelAria')"
      data-testid="thread-instances-bar"
    >
      <div v-if="activeThread.participants.length > 0" class="flex flex-wrap items-center gap-1.5">
        <button
          type="button"
          class="cursor-pointer rounded-full border px-2 py-0.5 text-tiny font-medium transition-colors"
          :class="!feed.screen.agent ? 'border-ink bg-ink text-bg' : 'border-line bg-surface-2 text-muted hover:text-ink'"
          @click="feed.showScreen({ kind: 'thread', itemId: activeThread.itemId, subItemId: feed.screen.subItemId })"
        >
          {{ t('team.allParticipants', { count: activeThread.participants.length }) }}
        </button>
        <button
          v-for="participant in activeThread.participants"
          :key="participant"
          type="button"
          class="inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2 py-0.5 text-tiny font-medium transition-colors"
          :class="
            feed.screen.agent === participant
              ? 'border-ink bg-ink text-bg'
              : 'border-line bg-surface-2 text-ink hover:bg-hover'
          "
          @click="feed.showScreen({ kind: 'thread', itemId: activeThread.itemId, agent: participant, subItemId: feed.screen.subItemId })"
        >
          <AgentPortrait :who="participant" :size="16" />
          <span>{{ agentName(participant) }}</span>
          <span
            v-if="feed.stateOf(participant) === 'thinking' || feed.stateOf(participant) === 'sending'"
            class="size-1.5 rounded-full bg-ok motion-safe:animate-pulse"
            aria-hidden="true"
          />
        </button>
      </div>
      <div v-if="activeThread.subthreads.length > 0" class="flex flex-wrap items-center gap-1.5" data-testid="thread-subthreads-bar">
        <span class="text-tiny font-medium text-muted">{{ t('team.subthreads') }}</span>
        <button
          v-for="sub in activeThread.subthreads"
          :key="sub.itemId"
          type="button"
          class="inline-flex max-w-64 cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-tiny font-medium transition-colors"
          :class="
            feed.screen.subItemId === sub.itemId
              ? 'border-ink bg-ink text-bg'
              : 'border-line bg-surface-2 text-ink hover:bg-hover'
          "
          :title="sub.title"
          @click="
            feed.showScreen({
              kind: 'thread',
              itemId: activeThread.itemId,
              agent: feed.screen.agent,
              subItemId: feed.screen.subItemId === sub.itemId ? undefined : sub.itemId,
            })
          "
        >
          <span
            class="shrink-0 font-mono"
            :class="feed.screen.subItemId === sub.itemId ? 'text-bg/75' : 'text-muted'"
          >
            {{ sub.publicId ?? sub.itemId }}
          </span>
          <span class="truncate">{{ sub.title }}</span>
        </button>
      </div>
    </div>
    <LogsFilterBar
      v-if="feed.screen.kind === 'logs' && logs.items.length > 0"
      v-model="logsFilter"
    />
    <div class="relative flex min-h-0 flex-1 flex-col">
      <section ref="scroller" :class="BODY_CLASSES" @scroll="handleScroll">
      <TaskRunMini v-if="liveRunCard" :card="liveRunCard" :target="liveRunCardEl" :root="scroller ?? null" />
      <UiNotice v-if="clearFailure" class="mb-6" :text="clearFailure" @close="clearFailure = null" />
      <TriageChannelPanel v-if="feed.screen.kind === 'triage'" />
      <LogsChannelPanel v-else-if="feed.screen.kind === 'logs'" :filter="logsFilter" />
      <UiEmpty v-if="projectsStore.loaded && projectsStore.selected === null" class="m-auto" :title="t('team.noProjectTitle')" :text="t('team.noProjectText')">
        <template #mascot>
          <VokiaMascot look="tudo-em-dia" />
        </template>
      </UiEmpty>
      <UiEmpty
        v-else-if="!hasVisibleElements && feed.feed.length === 0"
        class="m-auto"
        :title="t('team.emptyFeedTitle')"
        :text="t('team.emptyFeedHint')"
      >
        <template #mascot>
          <VokiaMascot look="tudo-em-dia" />
        </template>
        <template #action>
          <div
            data-testid="empty-feed-flow-guide"
            class="mt-2 flex w-full max-w-[540px] flex-wrap items-center justify-center gap-2 rounded-md border border-line bg-surface/60 px-3 py-2 text-tiny"
          >
            <div class="flex items-center gap-1.5">
              <span class="font-semibold text-ink">{{ t('team.flowGuide.cardStep') }}</span>
              <span class="text-muted">{{ t('team.flowGuide.cardDesc') }}</span>
            </div>
            <span class="text-faint" aria-hidden="true">→</span>
            <div class="flex items-center gap-1.5">
              <span class="font-semibold text-ink">{{ t('team.flowGuide.threadStep') }}</span>
              <span class="text-muted">{{ t('team.flowGuide.threadDesc') }}</span>
            </div>
            <span class="text-faint" aria-hidden="true">→</span>
            <div class="flex items-center gap-1.5">
              <span class="font-semibold text-ink">{{ t('team.flowGuide.artifactStep') }}</span>
              <span class="text-muted">{{ t('team.flowGuide.artifactDesc') }}</span>
            </div>
          </div>
          <div
            data-testid="empty-feed-suggestions"
            class="mt-2 grid w-full max-w-[540px] grid-cols-1 gap-2 sm:grid-cols-2"
          >
            <button
              v-for="item in emptySuggestions"
              :key="item.id"
              type="button"
              :data-testid="`empty-suggestion-${item.id}`"
              class="group flex cursor-pointer flex-col items-start gap-1 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover focus-visible:outline-2 focus-visible:outline-ink"
              @click="applyEmptySuggestion(item.prompt)"
            >
              <span class="flex items-center gap-1.5 text-small font-semibold text-ink">
                <UiIcon :path="item.icon" :size="14" class="shrink-0 text-muted group-hover:text-ink" />
                <span>{{ item.title }}</span>
              </span>
              <span class="line-clamp-2 text-tiny text-muted">
                “{{ item.prompt.trim() }}…”
              </span>
            </button>
          </div>
        </template>
      </UiEmpty>
      <UiEmpty
        v-else-if="!hasVisibleElements"
        class="m-auto"
        :title="t('team.emptyScreenTitle', { label: screenLabel })"
      >
        <template #mascot>
          <VokiaMascot look="tudo-em-dia" />
        </template>
      </UiEmpty>
      <div v-if="feed.currentHistoryHasMore && feed.screen.kind !== 'logs'" class="mb-2 flex justify-center">
        <button
          type="button"
          :disabled="feed.currentHistoryLoading"
          :class="LOAD_OLDER_BUTTON_CLASSES"
          @click="handleLoadOlder"
        >
          {{ feed.currentHistoryLoading ? t('team.loadingOlderMessages') : t('team.loadOlderMessages') }}
        </button>
      </div>
      <ol
        v-if="feed.screen.kind !== 'logs'"
        ref="timelineList"
        class="flex w-full min-w-0 flex-col gap-1.5"
        :style="{
          paddingTop: `${virtualTimeline.virtualWindow.value.paddingTop}px`,
          paddingBottom: `${virtualTimeline.virtualWindow.value.paddingBottom}px`,
        }"
      >
        <li
          v-for="item in virtualTimeline.visibleItems.value"
          :key="item.key"
          :ref="(element) => virtualTimeline.observeItem(item.key, element)"
        >
          <template v-if="item.type === 'task-run'">
            <div
              v-if="runCardById.get(item.executionId) && projectsStore.selected"
              :ref="(element) => bindRunCard(item.executionId, element)"
              class="my-1 scroll-mt-12"
            >
              <TaskRunCard
                :card="runCardById.get(item.executionId)!"
                :project-id="projectsStore.selected.id"
                :absorbed="feed.absorbedByExecution.get(item.executionId) ?? []"
                @open-artifact="lightboxArtifact = $event"
              />
            </div>
          </template>
          <div v-else-if="item.type === 'artifact'" class="flex flex-col gap-1.5 py-1" data-testid="thread-artifact">
            <p class="text-caption text-muted">
              {{ t('taskCard.artifact.produced', { agent: item.artifact.author ? agentName(item.artifact.author) : t('artifacts.document.anonymousAuthor'), title: item.artifact.title }) }}
            </p>
            <ArtifactMiniPreview :artifact="item.artifact" @open="lightboxArtifact = $event" />
          </div>
          <div v-else-if="item.type === 'group'" class="flex flex-col gap-2">
            <div
              v-for="(message, index) in item.messages"
              :key="index"
              :data-message-key="messageKeyOf(message)"
              :class="highlightedMessageKey === messageKeyOf(message) ? HIGHLIGHT_MESSAGE_CLASSES : undefined"
            >
              <MessageEntry :entry="message" />
            </div>
          </div>
          <AutoPermissionGroup v-else-if="item.type === 'permissions'" :agent="item.agent" :results="item.results" />
          <div
            v-else
            :data-message-key="messageKeyOf(item.entry)"
            :class="highlightedMessageKey === messageKeyOf(item.entry) ? HIGHLIGHT_MESSAGE_CLASSES : undefined"
          >
            <MessageEntry :entry="item.entry" />
          </div>
        </li>
      </ol>
      <div
        v-if="feed.screen.kind !== 'logs' && (screenPermissions[0] || consentCards.length > 0 || screenResolvedDecisions.length > 0 || screenDecisionCards.length > 0 || visibleMemorySuggestions.length > 0)"
        class="mt-2 flex w-full min-w-0 flex-col gap-2"
      >
        <PermissionRow v-if="screenPermissions[0]" :key="screenPermissions[0].id" :permission="screenPermissions[0]" :pending-count="screenPermissions.length" />
        <DecisionCard v-for="card in consentCards" :key="card.key" :card="card" as-message />
        <DecisionCard v-for="entry in screenResolvedDecisions" :key="`resolved-${entry.key}`" :card="entry.card!" :resolved="entry" as-message />
        <DecisionCard v-for="card in screenDecisionCards" :key="card.key" :card="card" as-message />
        <MemorySuggestionCard
          v-for="suggestion in visibleMemorySuggestions"
          :key="suggestion.id"
          :suggestion="suggestion"
        />
      </div>
      <div
        role="status"
        :aria-label="pendingLabel"
        :class="STATUS_GROUP_LIST_CLASSES"
      >
        <div
          v-for="run in scopedLiveRuns"
          :key="run.entry.agent.id"
          :class="LIVE_BLOCK_CLASSES"
          data-testid="activity-live-block"
        >
          <span class="relative mt-0.5 flex shrink-0" aria-hidden="true">
            <AgentPortrait :who="run.entry.agent.id" :size="PORTRAIT_SIZES.chat" live animated />
            <span :class="STATUS_DOT_CLASSES" />
          </span>
          <AgentThinking
            :agent="run.entry.agent"
            :state="run.entry.state"
            :since="run.entry.since"
            :activity="run.activity"
            :item-id="activeThreadItemId"
          />
        </div>
        <div
          v-for="group in quietGroups"
          :key="group.state"
          :class="STATUS_GROUP_CLASSES"
        >
          <div :class="STATUS_PORTRAITS_CLASSES" aria-hidden="true">
            <span v-for="entry in group.entries" :key="entry.agent.id" class="relative flex shrink-0">
              <AgentPortrait :who="entry.agent.id" :size="PORTRAIT_SIZES.chat" live animated />
              <span :class="STATUS_DOT_CLASSES" />
            </span>
          </div>
          <div class="flex min-w-0 flex-1 flex-col gap-2">
            <AgentThinking
              v-for="entry in group.entries"
              :key="entry.agent.id"
              :agent="entry.agent"
              :state="entry.state"
              :since="entry.since"
              :item-id="activeThreadItemId"
            />
          </div>
        </div>
      </div>
      <ol
        v-if="feed.screen.kind !== 'logs' && queueItems.length > 0"
        :aria-label="t('team.queue.pendingLabel')"
        class="mt-3 flex w-full min-w-0 flex-col gap-3"
      >
        <li v-for="request in queueItems" :key="request.id">
          <QueuedEntry :request="request" />
        </li>
      </ol>
      </section>
      <button
        v-if="!followingEnd && hasVisibleElements"
        type="button"
        :class="JUMP_TO_END_BUTTON_CLASSES"
        :aria-label="t('team.jumpToLatest')"
        :title="t('team.jumpToLatest')"
        data-testid="jump-to-latest"
        @click="jumpToEnd()"
      >
        <UiIcon :path="JUMP_TO_END_ICON" :size="16" />
      </button>
    </div>
    <ConversationComposer
      v-if="projectsStore.selected !== null && feed.screen.kind !== 'triage' && feed.screen.kind !== 'logs'"
    >
      <template #top>
        <TaskProgressTimeline v-if="latestRunCard" :card="latestRunCard" />
      </template>
    </ConversationComposer>
    <ArtifactLightbox :artifact="lightboxArtifact" @close="lightboxArtifact = null" />
  </section>
</template>
