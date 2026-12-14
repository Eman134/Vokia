import { computed, onScopeDispose, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { onEvent } from './eventRegistry'
import {
  type Agent,
  type AgentState,
  type TurnActivity,
  type VokiaAgentState,
  type VokiaGoalState,
  type VokiaPermission,
  type VokiaRequestSettled,
  type VokiaTaskResult,
} from './events'
import { agentName, selectActiveAgents } from './agents'
import { replicaOf } from './agentCopies'
import { isPendingState, selectPendingAgents } from './pendingAgents'
import {
  buildTimeline,
  executionExtras,
  partitionThread,
  screenEntries,
  type ConversationScreen,
  type ExecutionWindow,
  type FeedEntry,
  type ThreadPartition,
  type TimelineItem,
} from './timeline'
import { useTaskCards } from './taskCard/useTaskCards'
import { useChannels } from '../channels/useChannels'
import { GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { answerPermission, type AgentProfile } from './teamApi'
import { useAgentControl } from '../panel/useAgentControl'
import {
  clearConversation,
  fetchDbProblem,
  loadHistoryPage,
  loadThreadSummaries,
  type ClearConversationScope,
  type LoadHistoryPageOptions,
  type ThreadSummary,
} from '../projects/projectsApi'
import { useProjects } from '../projects/useProjects'
import { pauseNotice } from '../panel/nowCopy'
import { useRoster } from './useRoster'
import { projectAgentKey } from './projectAgentKey'
import { goalNotice } from './goalCopy'
import { useConsole } from '../console/useConsole'
import { useBacklog } from '../backlog/useBacklog'
import { useRequests } from './useRequests'
import { useTurnPlans } from './useTurnPlans'

const GENERAL_SCREEN: ConversationScreen = { kind: 'channel', channel: GENERAL_CHANNEL_NAME }

export const useFeed = defineStore('feed', () => {
  const feed = ref<FeedEntry[]>([])
  const threadSummaries = ref<ThreadSummary[]>([])
  const roster = useRoster()
  const statesByKey = ref<Record<string, AgentState>>({})
  const stateSinceByKey = ref<Record<string, number>>({})
  const stateItemByKey = ref<Record<string, string | undefined>>({})
  const stateChannelByKey = ref<Record<string, number | undefined>>({})
  const globalStates = ref<Record<Agent, AgentState>>({})
  const globalStateSince = ref<Partial<Record<Agent, number>>>({})
  const globalStateItem = ref<Record<Agent, string | undefined>>({})
  const liveActivity = ref<Record<string, TurnActivity>>({})
  const liveActivityItem = ref<Record<string, string | undefined>>({})
  const liveChildren = ref<Record<string, import('./events').AgentChildNode[]>>({})
  const permissions = ref<VokiaPermission[]>([])
  const control = useAgentControl()
  const projects = useProjects()
  const pausesLoaded = ref(false)
  const activity = ref<Record<string, AgentState>>({})
  const lastProject = ref<Record<Agent, number | null>>({})
  const screen = ref<ConversationScreen>(GENERAL_SCREEN)
  let requestSettledHandler: ((event: VokiaRequestSettled) => void) | null = null

  function mapForSelectedProject<T>(
    byKey: Record<string, T>,
    globalMap: Record<string, T>,
  ): Record<string, T> {
    const projectId = projects.selected?.id ?? null
    if (projectId === null) {
      return { ...globalMap }
    }
    const prefix = `${projectId}:`
    const scoped: Record<string, T> = { ...globalMap }
    for (const [key, value] of Object.entries(byKey)) {
      if (key.startsWith(prefix)) {
        scoped[key.slice(prefix.length)] = value
      }
    }
    return scoped
  }

  const states = computed<Record<Agent, AgentState>>(() =>
    mapForSelectedProject(statesByKey.value, globalStates.value),
  )
  const stateSince = computed<Partial<Record<Agent, number>>>(() =>
    mapForSelectedProject(stateSinceByKey.value, globalStateSince.value as Record<string, number>),
  )
  const stateItem = computed<Record<Agent, string | undefined>>(() =>
    mapForSelectedProject(stateItemByKey.value, globalStateItem.value),
  )
  const stateChannel = computed<Record<Agent, number | undefined>>(() =>
    mapForSelectedProject(stateChannelByKey.value, {}),
  )

  function stateOf(agent: Agent): AgentState {
    return states.value[agent] ?? 'idle'
  }

  const thinkingAgent = computed<AgentProfile | undefined>(() =>
    roster.agents.find((agent) => stateOf(agent.id) === 'thinking'),
  )
  const pendingAgent = computed<AgentProfile | undefined>(
    () => thinkingAgent.value ?? roster.agents.find((agent) => stateOf(agent.id) === 'sending'),
  )
  const pendingSince = computed<number | undefined>(() =>
    pendingAgent.value ? stateSince.value[pendingAgent.value.id] : undefined,
  )
  function itemOf(agent: Agent): string | undefined {
    return stateItem.value[agent]
  }
  function activeAgentsForItems(itemIds: ReadonlySet<string>): Set<Agent> {
    const agents = new Set<Agent>()
    for (const [agent, agentItemId] of Object.entries(stateItem.value)) {
      if (agentItemId !== undefined && itemIds.has(agentItemId) && stateOf(agent) !== 'idle') {
        agents.add(agent)
      }
    }
    return agents
  }
  function profileForPending(id: Agent): AgentProfile {
    const existing = roster.profileOf(id)
    if (existing) return existing
    const replica = replicaOf(id)
    const base = replica ? roster.profileOf(replica.base) : undefined
    return {
      id,
      name: roster.nameOf(id),
      role: base?.role ?? '',
      avatar: roster.avatarOf(id),
      cli: base?.cli ?? '',
      model: base?.model ?? '',
      command: base?.command ?? '',
      builtin: base?.builtin ?? false,
      extraInstructions: base?.extraInstructions ?? '',
      followDefaultLlm: base?.followDefaultLlm ?? true,
      fallback: base?.fallback ?? [],
    }
  }
  const pendingAgents = computed<AgentProfile[]>(() => {
    const known = selectPendingAgents(roster.agents, states.value)
    const knownIds = new Set(roster.agents.map((agent) => agent.id))
    const extras = Object.entries(states.value)
      .filter(([id, state]) => !knownIds.has(id) && isPendingState(state))
      .map(([id]) => profileForPending(id))
    return [...known, ...extras]
  })
  function sinceOf(agent: Agent): number | undefined {
    return stateSince.value[agent]
  }
  const activeAgents = computed<AgentProfile[]>(() => {
    const known = selectActiveAgents(roster.agents, states.value)
    const knownIds = new Set(roster.agents.map((agent) => agent.id))
    const extras = Object.entries(states.value)
      .filter(([id, state]) => !knownIds.has(id) && state !== 'idle')
      .map(([id]) => profileForPending(id))
    return [...known, ...extras]
  })
  function waitingFor(agent: Agent): Agent[] {
    if (stateOf(agent) !== 'waiting') return []
    const myItem = stateItem.value[agent]
    const targets = new Set<Agent>()
    for (const [other, state] of Object.entries(states.value)) {
      if (other === agent || (state !== 'thinking' && state !== 'sending')) continue
      if (myItem !== undefined && stateItem.value[other] === myItem) {
        targets.add(other)
      }
    }
    if (targets.size > 0) return [...targets]
    for (let i = feed.value.length - 1; i >= 0; i -= 1) {
      const entry = feed.value[i]!
      if (entry.type === 'message' && entry.from === agent && entry.to !== 'user') {
        const targetState = stateOf(entry.to)
        if (targetState === 'thinking' || targetState === 'sending') {
          targets.add(entry.to)
          break
        }
      }
    }
    return [...targets]
  }
  function waitingLabel(agent: Agent): string | undefined {
    const targets = waitingFor(agent)
    if (targets.length === 0) return undefined
    return t('panel.waitingFor', { name: targets.map((id) => roster.nameOf(id)).join(', ') })
  }
  const channels = useChannels()
  const projectPermissions = computed(() =>
    permissions.value.filter((permission) => isSelectedProject(permission.projectId)),
  )
  // Na thread de um card, cada execução vira um card vivo: o andamento dela sai da conversa e vai para o card.
  // useTaskCards é lido aqui dentro, e não no setup, porque ele também depende deste store.
  const threadCards = computed(() => {
    const current = screen.value
    return current.kind === 'thread' ? useTaskCards().cardsOf(projects.selected?.id ?? null, current.itemId) : []
  })
  const threadPartition = computed<ThreadPartition | null>(() => {
    const current = screen.value
    if (current.kind !== 'thread') return null
    const threadAgents = activeAgentsForItems(new Set([current.subItemId ?? current.itemId]))
    const windows: ExecutionWindow[] = threadCards.value.map((card) => card.execution)
    return partitionThread(screenEntries(feed.value, current, channels.allChannels, threadAgents), windows)
  })
  const timeline = computed<TimelineItem[]>(() => {
    const current = screen.value
    if (current.kind === 'triage') {
      const triagingIds = useBacklog().triagingIds
      return buildTimeline(screenEntries(feed.value, current, channels.allChannels, activeAgentsForItems(triagingIds), triagingIds))
    }
    const partition = threadPartition.value
    if (partition !== null) {
      const cards = threadCards.value
      const extras = executionExtras(
        cards.map((card) => card.execution),
        cards.flatMap((card) => card.artifacts),
      )
      return buildTimeline(partition.visible, false, extras)
    }
    return buildTimeline(screenEntries(feed.value, current, channels.allChannels), current.kind === 'logs')
  })
  const absorbedByExecution = computed(() => threadPartition.value?.absorbed ?? new Map<number, FeedEntry[]>())

  async function restoreHistory(): Promise<void> {
    try {
      const problem = await fetchDbProblem()
      if (problem !== null) {
        feed.value.push({ type: 'error', message: problem.reason })
        return
      }
      await projects.load()
      await restorePauses()
      const selectedId = projects.selected?.id
      historyPages.value = {}
      threadSummaries.value = []
      feed.value = []
      if (selectedId !== undefined) {
        const [summaries] = await Promise.all([
          loadThreadSummaries(selectedId).catch(() => [] as ThreadSummary[]),
          ensureScreenHistoryLoaded(screen.value),
        ])
        if (projects.selected?.id === selectedId) {
          threadSummaries.value = summaries
        }
      }
    } catch (error) {
      feed.value.push({
        type: 'error',
        message: t('team.feed.loadHistoryError', { error: String(error) }),
      })
    }
  }

  async function clearFeed(): Promise<void> {
    const project = projects.selected
    if (project === null) {
      return
    }
    const current = screen.value
    const triagingIds = current.kind === 'triage' ? useBacklog().triagingIds : new Set<string>()
    let scope: ClearConversationScope = { kind: 'all' }
    if (current.kind === 'agent') {
      scope = { kind: 'agent', agent: current.agent }
    } else if (current.kind === 'copy') {
      scope = { kind: 'copy', agent: current.copyId }
    } else if (current.kind === 'channel') {
      scope =
        current.channel === GENERAL_CHANNEL_NAME
          ? { kind: 'general' }
          : { kind: 'channel', channelId: current.channel }
    } else if (current.kind === 'thread') {
      scope = { kind: 'thread', itemId: current.itemId }
    } else if (current.kind === 'triage') {
      scope = { kind: 'triage', itemIds: [...triagingIds] }
    }
    await clearConversation(project.id, scope)
    historyPages.value = {}
    if (scope.kind === 'all') {
      feed.value = []
      threadSummaries.value = []
      useConsole().forgetProject(project.id)
      useTurnPlans().forgetProject(project.id)
      return
    }
    if (scope.kind === 'thread' && scope.itemId) {
      threadSummaries.value = threadSummaries.value.filter((summary) => summary.itemId !== scope.itemId)
    } else if (scope.kind === 'triage' && scope.itemIds && scope.itemIds.length > 0) {
      const cleared = new Set(scope.itemIds)
      threadSummaries.value = threadSummaries.value.filter((summary) => !cleared.has(summary.itemId))
    }
    const threadAgents =
      current.kind === 'thread'
        ? activeAgentsForItems(new Set([current.subItemId ?? current.itemId]))
        : current.kind === 'triage'
          ? activeAgentsForItems(triagingIds)
          : undefined
    const toRemove = new Set(screenEntries(feed.value, current, channels.allChannels, threadAgents, triagingIds))
    feed.value = feed.value.filter((entry) => !toRemove.has(entry))
  }

  async function restorePauses(): Promise<void> {
    try {
      await control.load()
      await useRequests().load()
      pausesLoaded.value = true
    } catch (error) {
      feed.value.push({
        type: 'error',
        message: t('team.feed.loadPausesError', { error: String(error) }),
      })
    }
  }

  function onRequestSettled(handler: (event: VokiaRequestSettled) => void): void {
    requestSettledHandler = handler
  }

  function isSelectedProject(projectId: number | null | undefined): boolean {
    return projectId === null || projectId === undefined || projectId === (projects.selected?.id ?? null)
  }

  const unregisterEvents = [
    onEvent('message', (event) => {
      if (isSelectedProject(event.projectId)) {
        feed.value.push(event)
      }
    }),
    onEvent('error', (event) => feed.value.push(event)),
    onEvent('agent-activity', (event) => {
      const key = projectAgentKey(event.projectId, event.agent)
      liveActivity.value[key] = event.activity
      if (event.itemId !== undefined) {
        liveActivityItem.value[key] = event.itemId
      } else {
        delete liveActivityItem.value[key]
      }
    }),
    onEvent('context-compacted', (event) => {
      if (event.projectId === projects.selected?.id) {
        notify(
          t(`contextCompaction.${event.scope}`, {
            agent: agentName(event.agent),
            before: event.beforeTokens,
            after: event.afterTokens,
          }),
        )
      }
    }),
    onEvent('turn-continuation', (event) => {
      if (event.projectId === projects.selected?.id) {
        feed.value.push(event)
      }
    }),
    onEvent('agent-state', (event) => {
      recordState(event)
      recordActivity(event)
    }),
    onEvent('agent-children', (event) => {
      const resolvedProjectId = event.projectId ?? lastProject.value[event.agent] ?? null
      if (resolvedProjectId === null) return
      const key = projectAgentKey(resolvedProjectId, event.agent)
      if (event.children.length > 0) {
        liveChildren.value[key] = event.children
      } else {
        delete liveChildren.value[key]
      }
    }),
    onEvent('permission', (event) => permissions.value.push(event)),
    onEvent('permission-closed', (event) => {
      const closed = permissions.value.find((permission) => permission.id === event.id)
      if (closed && isSelectedProject(event.projectId)) {
        feed.value.push({
          type: 'permission-result',
          agent: closed.agent,
          detail: closed.detail,
          outcome: event.outcome,
          time: Date.now(),
        })
      }
      permissions.value = permissions.value.filter((permission) => permission.id !== event.id)
    }),
    onEvent('permission-by-rule', (event) => {
      if (isSelectedProject(event.projectId)) {
        feed.value.push({
          type: 'permission-result',
          agent: event.agent,
          detail: event.detail,
          outcome: event.mode ?? 'project-rule',
          time: Date.now(),
        })
      }
    }),
    onEvent('request-settled', (event) => requestSettledHandler?.(event)),
    onEvent('goal-state', showGoalState),
    onEvent('task-result', showTaskResult),
    onEvent('usage-limit-failed', (event) => {
      if (event.projectId === projects.selected?.id) {
        feed.value.push({ ...event, time: Date.now() })
      }
    }),
  ]
  onScopeDispose(() => unregisterEvents.forEach((unregister) => unregister()))

  function showTaskResult(event: VokiaTaskResult): void {
    if (event.projectId === projects.selected?.id) {
      feed.value.push(event)
    }
  }

  // O aviso não leva projectId no feed: só entra quando o projeto do evento é o aberto.
  function showGoalState(event: VokiaGoalState): void {
    if (event.projectId !== projects.selected?.id) {
      return
    }
    const text = goalNotice(event)
    if (text !== null) {
      notify(text)
    }
  }

  function recordState({ agent, state, itemId, channelId, projectId }: VokiaAgentState): void {
    if (projectId === null) {
      if ((globalStates.value[agent] ?? 'idle') !== state || globalStateItem.value[agent] !== itemId) {
        globalStateSince.value[agent] = Date.now()
      }
      globalStates.value[agent] = state
      if (state === 'idle' || itemId === undefined) {
        delete globalStateItem.value[agent]
      } else {
        globalStateItem.value[agent] = itemId
      }
      return
    }
    const key = projectAgentKey(projectId, agent)
    if ((statesByKey.value[key] ?? 'idle') !== state || stateItemByKey.value[key] !== itemId) {
      stateSinceByKey.value[key] = Date.now()
    }
    statesByKey.value[key] = state
    if (state === 'idle' || channelId === undefined) {
      delete stateChannelByKey.value[key]
    } else {
      stateChannelByKey.value[key] = channelId
    }
    if (state === 'idle' || itemId === undefined) {
      delete stateItemByKey.value[key]
    } else {
      stateItemByKey.value[key] = itemId
    }
  }

  function recordActivity({ agent, state, projectId }: VokiaAgentState): void {
    if (projectId === null) {
      return
    }
    lastProject.value[agent] = projectId
    activity.value[projectAgentKey(projectId, agent)] = state
    if (state === 'idle') {
      dropLiveActivity(projectId, agent)
      useTurnPlans().markFinished(projectId, agent)
    }
  }

  function dropLiveActivity(projectId: number | null, agent: Agent): void {
    if (projectId === null) {
      return
    }
    const key = projectAgentKey(projectId, agent)
    delete liveActivity.value[key]
    delete liveActivityItem.value[key]
    delete liveChildren.value[key]
  }

  function childrenOf(agent: Agent): import('./events').AgentChildNode[] {
    const project = projects.selected
    if (project === null) return []
    return liveChildren.value[projectAgentKey(project.id, agent)] ?? []
  }

  function liveActivityOf(agent: Agent, itemId?: string): TurnActivity | undefined {
    const project = projects.selected
    if (project === null) return undefined
    const key = projectAgentKey(project.id, agent)
    if (itemId !== undefined && liveActivityItem.value[key] !== itemId) {
      return undefined
    }
    return liveActivity.value[key]
  }

  function stepLabelOf(agent: Agent, projectId?: number): string | undefined {
    const resolvedProjectId = projectId ?? projects.selected?.id ?? lastProject.value[agent] ?? null
    if (resolvedProjectId === null) return undefined
    const label = liveActivity.value[projectAgentKey(resolvedProjectId, agent)]?.currentStepLabel?.trim()
    return label ? label : undefined
  }

  function projectsOf(agent: Agent): number[] {
    return Object.entries(activity.value)
      .filter(([key, state]) => state !== 'idle' && key.endsWith(`:${agent}`))
      .map(([key]) => Number(key.split(':')[0]))
  }

  async function togglePause(agent: Agent): Promise<void> {
    try {
      const pausing = !control.isPaused(agent)
      await (pausing ? control.pause(agent) : control.resume(agent))
      feed.value.push({ type: 'notice', text: pauseNotice(agentName(agent), pausing), time: Date.now() })
    } catch (error) {
      feed.value.push({ type: 'error', message: String(error) })
    }
  }

  async function decidePermission(
    id: string,
    allow: boolean,
    always = false,
    reason?: string,
    root = false,
  ): Promise<void> {
    try {
      await answerPermission(id, allow, always, reason, root)
    } catch (error) {
      feed.value.push({ type: 'error', message: String(error) })
      permissions.value = permissions.value.filter((permission) => permission.id !== id)
    }
  }

  function notify(text: string): void {
    feed.value.push({ type: 'notice', text, time: Date.now() })
  }

  interface HistoryPageState {
    nextBeforeId: number | null
    hasMore: boolean
    loading: boolean
    loaded: boolean
  }

  const INITIAL_HISTORY_PAGE_SIZE = 30
  const OLDER_HISTORY_PAGE_SIZE = 40
  const historyPages = ref<Record<string, HistoryPageState>>({})

  function historyScopeFor(
    target: ConversationScreen,
  ): ({ key: string } & LoadHistoryPageOptions) | null {
    if (target.kind === 'all') {
      return { key: 'all', scopeKind: 'all' }
    }
    if (target.kind === 'channel') {
      if (target.channel === GENERAL_CHANNEL_NAME) {
        return { key: 'general', scopeKind: 'general' }
      }
      return { key: `channel:${target.channel}`, scopeKind: 'channel', channelId: target.channel }
    }
    if (target.kind === 'thread') {
      const id = target.subItemId ?? target.itemId
      return { key: `thread:${id}`, scopeKind: 'thread', itemId: id }
    }
    if (target.kind === 'agent') {
      return { key: `agent:${target.agent}`, scopeKind: 'agent', agent: target.agent }
    }
    if (target.kind === 'copy') {
      return { key: `agent:${target.copyId}`, scopeKind: 'agent', agent: target.copyId }
    }
    return null
  }

  function entryDedupKey(entry: FeedEntry): string {
    if (entry.type === 'message' && typeof entry.id === 'number') {
      return `id:${entry.id}`
    }
    if (entry.type === 'message') {
      return `msg:${entry.time}:${entry.from}:${entry.to}:${entry.itemId ?? ''}:${entry.channelId ?? ''}:${entry.text.slice(0, 64)}`
    }
    if (entry.type === 'task-result') {
      return `tr:${entry.time}:${entry.itemId ?? ''}:${entry.objective}`
    }
    return `other:${entry.type}:${'time' in entry ? entry.time : 0}`
  }

  function mergeHistoryEntries(incoming: FeedEntry[]): void {
    if (incoming.length === 0) return
    const existingKeys = new Set<string>()
    const existingFallbackKeys = new Set<string>()
    for (const entry of feed.value) {
      existingKeys.add(entryDedupKey(entry))
      if (entry.type === 'message') {
        existingFallbackKeys.add(
          `msg:${entry.time}:${entry.from}:${entry.to}:${entry.itemId ?? ''}:${entry.channelId ?? ''}:${entry.text.slice(0, 64)}`,
        )
      }
    }
    const added: FeedEntry[] = []
    for (const entry of incoming) {
      const key = entryDedupKey(entry)
      const fallbackKey =
        entry.type === 'message'
          ? `msg:${entry.time}:${entry.from}:${entry.to}:${entry.itemId ?? ''}:${entry.channelId ?? ''}:${entry.text.slice(0, 64)}`
          : key
      if (existingKeys.has(key) || existingFallbackKeys.has(fallbackKey)) continue
      existingKeys.add(key)
      existingFallbackKeys.add(fallbackKey)
      added.push(entry)
    }
    if (added.length === 0) return
    const merged = [...added, ...feed.value]
    merged.sort((a, b) => {
      const timeA = 'time' in a ? a.time : 0
      const timeB = 'time' in b ? b.time : 0
      if (timeA !== timeB) return timeA - timeB
      const idA = a.type === 'message' && typeof a.id === 'number' ? a.id : Number.MAX_SAFE_INTEGER
      const idB = b.type === 'message' && typeof b.id === 'number' ? b.id : Number.MAX_SAFE_INTEGER
      return idA - idB
    })
    feed.value = merged
  }

  async function fetchHistoryPageFor(
    target: ConversationScreen,
    beforeId: number | null,
  ): Promise<void> {
    const projectId = projects.selected?.id
    const scope = historyScopeFor(target)
    if (projectId === undefined || scope === null) return
    const current = historyPages.value[scope.key]
    if (current?.loading) return
    historyPages.value = {
      ...historyPages.value,
      [scope.key]: {
        nextBeforeId: current?.nextBeforeId ?? null,
        hasMore: current?.hasMore ?? false,
        loading: true,
        loaded: current?.loaded ?? false,
      },
    }
    try {
      const page = await loadHistoryPage(projectId, {
        scopeKind: scope.scopeKind,
        channelId: scope.channelId,
        itemId: scope.itemId,
        agent: scope.agent,
        beforeId,
        limit: beforeId === null ? INITIAL_HISTORY_PAGE_SIZE : OLDER_HISTORY_PAGE_SIZE,
      })
      if (projects.selected?.id !== projectId) return
      mergeHistoryEntries(page.events as FeedEntry[])
      historyPages.value = {
        ...historyPages.value,
        [scope.key]: {
          nextBeforeId: page.nextBeforeId,
          hasMore: page.hasMore,
          loading: false,
          loaded: true,
        },
      }
    } catch {
      if (projects.selected?.id !== projectId) return
      historyPages.value = {
        ...historyPages.value,
        [scope.key]: {
          nextBeforeId: current?.nextBeforeId ?? null,
          hasMore: current?.hasMore ?? false,
          loading: false,
          loaded: current?.loaded ?? false,
        },
      }
    }
  }

  async function ensureThreadHistory(itemId: string): Promise<void> {
    await ensureScreenHistoryLoaded({ kind: 'thread', itemId })
  }

  async function ensureScreenHistoryLoaded(target: ConversationScreen): Promise<void> {
    if (target.kind === 'triage') {
      const triagingIds = [...useBacklog().triagingIds]
      await Promise.all(triagingIds.map((itemId) => ensureScreenHistoryLoaded({ kind: 'thread', itemId })))
      return
    }
    const scope = historyScopeFor(target)
    if (scope === null) return
    const state = historyPages.value[scope.key]
    if (state?.loaded || state?.loading) return
    await fetchHistoryPageFor(target, null)
  }

  async function loadOlderHistory(): Promise<void> {
    const scope = historyScopeFor(screen.value)
    if (scope === null) return
    const state = historyPages.value[scope.key]
    if (!state || !state.hasMore || state.loading || state.nextBeforeId === null) return
    await fetchHistoryPageFor(screen.value, state.nextBeforeId)
  }

  const currentHistoryState = computed(() => {
    const scope = historyScopeFor(screen.value)
    return scope ? historyPages.value[scope.key] ?? null : null
  })
  const currentHistoryHasMore = computed(() => currentHistoryState.value?.hasMore ?? false)
  const currentHistoryLoading = computed(() => currentHistoryState.value?.loading ?? false)

  function showScreen(next: ConversationScreen): void {
    screen.value = next
    void ensureScreenHistoryLoaded(next)
  }

  // Trocar de projeto troca a conversa inteira: o feed em memória é do projeto anterior até recarregar do banco.
  watch(
    () => projects.selected?.id,
    (projectId, previous) => {
      historyPages.value = {}
      threadSummaries.value = []
      if (previous !== undefined) {
        screen.value = GENERAL_SCREEN
        feed.value = []
        if (projectId !== undefined) void restoreHistory()
      } else {
        showScreen(GENERAL_SCREEN)
      }
    },
  )

  return {
    feed,
    threadSummaries,
    states,
    stateSince,
    stateItem,
    stateChannel,
    stateOf,
    itemOf,
    activeAgentsForItems,
    sinceOf,
    thinkingAgent,
    pendingAgent,
    pendingSince,
    pendingAgents,
    liveActivityOf,
    childrenOf,
    stepLabelOf,
    activeAgents,
    waitingFor,
    waitingLabel,
    timeline,
    absorbedByExecution,
    screen,
    showScreen,
    permissions,
    projectPermissions,
    activity,
    lastProject,
    pausesLoaded,
    projectsOf,
    restoreHistory,
    restorePauses,
    ensureThreadHistory,
    loadOlderHistory,
    currentHistoryHasMore,
    currentHistoryLoading,
    clearFeed,
    togglePause,
    decidePermission,
    notify,
    onRequestSettled,
  }
})
