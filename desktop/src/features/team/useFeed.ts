import { onScopeDispose, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import type { Agent, VokiaRequestSettled } from './events'
import { agentName } from './agents'
import type { ConversationScreen, FeedEntry } from './timeline'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { useAgentControl } from '../panel/useAgentControl'
import { clearConversation, fetchDbProblem, listPermissionResults, loadThreadSummaries, type ClearConversationScope, type ThreadSummary } from '../projects/projectsApi'
import { useProjects } from '../projects/useProjects'
import { pauseNotice } from '../panel/nowCopy'
import { useConsole } from '../console/useConsole'
import { useDecisions } from '../decisions/useDecisions'
import { useBacklog } from '../backlog/useBacklog'
import { useRequests } from './useRequests'
import { useTaskCards } from './taskCard/useTaskCards'
import { useTurnPlans } from './useTurnPlans'
import { registerFeedEvents } from './feed/feedEvents'
import { clearScopeFor, mergeHistoryPage } from './feed/historyScope'
import { decisionMatchesScreen } from './conversation/useScreenInbox'
import { useAgentPresence } from './feed/useAgentPresence'
import { useAgentStateMaps } from './feed/useAgentStateMaps'
import { useFeedHistory } from './feed/useFeedHistory'
import { useFeedTimeline } from './feed/useFeedTimeline'
import { useLiveActivity } from './feed/useLiveActivity'
import { usePermissionRequests } from './feed/usePermissionRequests'

const GENERAL_SCREEN: ConversationScreen = { kind: 'channel', channel: GENERAL_CHANNEL_NAME }

// Fachada da conversa: o feed em memória, a tela aberta e o ciclo de carga e limpeza; o resto vem dos módulos de feed/.
export const useFeed = defineStore('feed', () => {
  const feed = ref<FeedEntry[]>([])
  const threadSummaries = ref<ThreadSummary[]>([])
  const screen = ref<ConversationScreen>(GENERAL_SCREEN)
  const pausesLoaded = ref(false)
  const control = useAgentControl()
  const projects = useProjects()
  const maps = useAgentStateMaps()
  const live = useLiveActivity()
  const presence = useAgentPresence(maps, feed)
  const permissions = usePermissionRequests(feed, isSelectedProject)
  const history = useFeedHistory(feed, screen)
  const view = useFeedTimeline(feed, screen, maps)
  let requestSettledHandler: ((event: VokiaRequestSettled) => void) | null = null

  function isSelectedProject(projectId: number | null | undefined): boolean {
    return projectId === null || projectId === undefined || projectId === (projects.selected?.id ?? null)
  }

  function notify(text: string): void {
    feed.value.push({ type: 'notice', text, time: Date.now() })
  }

  const unregisterEvents = registerFeedEvents({
    push: (entry) => feed.value.push(entry),
    notify,
    isSelectedProject,
    isOpenProject: (projectId) => projectId === projects.selected?.id,
    maps,
    live,
    permissions,
    requestSettled: (event) => requestSettledHandler?.(event),
  })
  onScopeDispose(() => unregisterEvents.forEach((unregister) => unregister()))

  function onRequestSettled(handler: (event: VokiaRequestSettled) => void): void {
    requestSettledHandler = handler
  }

  async function restorePauses(): Promise<void> {
    try {
      await control.load()
      await useRequests().load()
      pausesLoaded.value = true
    } catch (error) {
      feed.value.push({ type: 'error', message: t('team.feed.loadPausesError', { error: String(error) }) })
    }
  }

  async function loadProjectHistory(projectId: number): Promise<void> {
    const [summaries, permissionResults] = await Promise.all([
      loadThreadSummaries(projectId).catch(() => [] as ThreadSummary[]),
      listPermissionResults(projectId).catch(() => []),
      history.ensureLoaded(screen.value),
    ])
    if (projects.selected?.id !== projectId) return
    threadSummaries.value = summaries
    const restored = mergeHistoryPage(
      feed.value,
      permissionResults.map((result) => ({ type: 'permission-result' as const, ...result })),
    )
    if (restored !== null) feed.value = restored
  }

  async function restoreHistory(): Promise<void> {
    try {
      const problem = await fetchDbProblem()
      if (problem !== null) {
        feed.value.push({ type: 'error', message: problem.reason })
        return
      }
      await projects.load()
      await restorePauses()
      history.reset()
      threadSummaries.value = []
      feed.value = []
      const selectedId = projects.selected?.id
      if (selectedId !== undefined) await loadProjectHistory(selectedId)
    } catch (error) {
      feed.value.push({ type: 'error', message: t('team.feed.loadHistoryError', { error: String(error) }) })
    }
  }

  function forgetClearedDecisions(projectId: number, current: ConversationScreen, scope: ClearConversationScope): void {
    const triageIds = new Set(scope.kind === 'triage' ? (scope.itemIds ?? []) : [])
    const activeRootId = current.kind === 'thread' ? current.itemId : undefined
    useDecisions().forgetResolved((card) => {
      if (card.projectId !== projectId) return false
      if (scope.kind === 'all') return true
      if (scope.kind === 'triage') return card.itemId !== null && triageIds.has(card.itemId)
      return decisionMatchesScreen(card, current, activeRootId, false)
    })
  }

  function forgetClearedThreads(scope: ClearConversationScope): void {
    const cleared = new Set(scope.kind === 'thread' && scope.itemId ? [scope.itemId] : scope.kind === 'triage' ? (scope.itemIds ?? []) : [])
    if (cleared.size > 0) threadSummaries.value = threadSummaries.value.filter((summary) => !cleared.has(summary.itemId))
  }

  async function clearFeed(): Promise<void> {
    const project = projects.selected
    if (project === null) return
    const current = screen.value
    const scope = clearScopeFor(current, current.kind === 'triage' ? useBacklog().triagingIds : new Set())
    await clearConversation(project.id, scope)
    history.reset()
    await useTaskCards().reload(project.id)
    forgetClearedDecisions(project.id, current, scope)
    if (scope.kind === 'all') {
      feed.value = []
      threadSummaries.value = []
      useConsole().forgetProject(project.id)
      useTurnPlans().forgetProject(project.id)
      return
    }
    forgetClearedThreads(scope)
    const removed = new Set(view.entriesOf(current))
    feed.value = feed.value.filter((entry) => !removed.has(entry))
  }

  async function togglePause(agent: Agent): Promise<void> {
    try {
      const pausing = !control.isPaused(agent)
      await (pausing ? control.pause(agent) : control.resume(agent))
      notify(pauseNotice(agentName(agent), pausing))
    } catch (error) {
      feed.value.push({ type: 'error', message: String(error) })
    }
  }

  function showScreen(next: ConversationScreen): void {
    screen.value = next
    void history.ensureLoaded(next)
  }

  // Trocar de projeto troca a conversa inteira: o feed em memória é do projeto anterior até recarregar do banco.
  watch(
    () => projects.selected?.id,
    (projectId, previous) => {
      history.reset()
      threadSummaries.value = []
      if (previous === undefined) {
        showScreen(GENERAL_SCREEN)
        return
      }
      screen.value = GENERAL_SCREEN
      feed.value = []
      if (projectId !== undefined) {
        void Promise.all([restorePauses(), loadProjectHistory(projectId)])
      }
    },
  )

  return {
    feed,
    threadSummaries,
    states: maps.states,
    stateSince: maps.stateSince,
    stateItem: maps.stateItem,
    stateChannel: maps.stateChannel,
    stateOf: maps.stateOf,
    itemOf: maps.itemOf,
    activeAgentsForItems: maps.activeAgentsForItems,
    sinceOf: maps.sinceOf,
    sinceFor: maps.sinceFor,
    running: maps.running,
    thinkingAgent: presence.thinkingAgent,
    pendingAgent: presence.pendingAgent,
    pendingSince: presence.pendingSince,
    pendingAgents: presence.pendingAgents,
    liveActivityOf: live.liveActivityOf,
    liveActivityFor: live.liveActivityFor,
    waitsToReadMessage: live.waitsToReadMessage,
    childrenOf: live.childrenOf,
    stepLabelOf: live.stepLabelOf,
    activeAgents: presence.activeAgents,
    waitingFor: presence.waitingFor,
    waitingLabel: presence.waitingLabel,
    timeline: view.timeline,
    screen,
    showScreen,
    permissions: permissions.permissions,
    projectPermissions: permissions.projectPermissions,
    waitsPermission: permissions.waitsPermission,
    activity: live.activity,
    lastProject: live.lastProject,
    pausesLoaded,
    projectsOf: live.projectsOf,
    restoreHistory,
    restorePauses,
    ensureThreadHistory: history.ensureThreadHistory,
    loadOlderHistory: history.loadOlder,
    currentHistoryHasMore: history.hasMore,
    currentHistoryLoading: history.loading,
    clearFeed,
    togglePause,
    decidePermission: permissions.decide,
    onRequestSettled,
    notify,
  }
})
