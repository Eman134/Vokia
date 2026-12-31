import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useVisibleInterval } from '../../ui/pageVisibility'
import { currentTurn } from '../console/consoleTurn'
import { useConsole } from '../console/useConsole'
import { belongsToThread } from '../decisions/decisionThread'
import { useDecisions } from '../decisions/useDecisions'
import { useOrchestration } from '../orchestration/useOrchestration'
import { useAgentControl } from '../panel/useAgentControl'
import { useProjects } from '../projects/useProjects'
import { useUsageLimit } from '../usage/useUsageLimit'
import { speakingTurns, type PendingEphemeralTurn } from '../workHub/ephemeral/ephemeralTurnState'
import { useEphemeral } from '../workHub/ephemeral/useEphemeral'
import { dedupeActiveAgents, pickPrimaryStepLabel, type ActiveTurn } from './activeTurnsModel'
import { resolveAgentVisualState, resolveTurnStatusText } from './agentVisualState'
import type { ConsoleEntry, VokiaBatchProgress, VokiaDecision } from './events'
import { projectAgentKey } from './projectAgentKey'
import { detectStalledCommand } from './stalledTask'
import { useFeed } from './useFeed'
import { useRoster } from './useRoster'

const TURN_CLOCK_MS = 1000

interface TextClockEntry {
  text: string
  lastTextAt: number
}

// Fonte única de turnos em andamento (projetos + threads livres) para ActionBar, GlobalStatus, sidebar e conversa.
export const useActiveTurns = defineStore('activeTurns', () => {
  const feed = useFeed()
  const roster = useRoster()
  const projects = useProjects()
  const ephemeral = useEphemeral()
  const control = useAgentControl()
  const decisions = useDecisions()
  const consoleStore = useConsole()
  const orchestration = useOrchestration()
  const usageLimit = useUsageLimit()
  const now = ref(Date.now())
  const textClocks = new Map<string, TextClockEntry>()

  function lastTextAtFor(key: string, partialText: string | undefined): number | undefined {
    const trimmed = partialText?.trim() ?? ''
    if (!trimmed) {
      textClocks.delete(key)
      return undefined
    }
    const existing = textClocks.get(key)
    if (!existing || existing.text !== trimmed) {
      const updated = Date.now()
      textClocks.set(key, { text: trimmed, lastTextAt: updated })
      return updated
    }
    return existing.lastTextAt
  }

  function pendingPermissionForProject(projectId: number, agentId: string): boolean {
    return feed.permissions.some(
      (permission) =>
        !permission.roomId &&
        permission.agent === agentId &&
        (permission.projectId === null || permission.projectId === projectId),
    )
  }

  function pendingDecisionForProject(
    projectId: number,
    agentId: string,
    itemId: string | undefined,
  ): VokiaDecision | undefined {
    const matchingAgent = decisions.pending.filter(
      (decision) =>
        !decision.roomId &&
        decision.agent === agentId &&
        (decision.projectId === null || decision.projectId === projectId),
    )
    if (matchingAgent.length === 0) return undefined
    if (itemId) {
      const scoped = matchingAgent.find(
        (decision) =>
          decision.itemId !== null &&
          (belongsToThread(decision.itemId, itemId) || belongsToThread(itemId, decision.itemId)),
      )
      if (scoped) return scoped
    }
    return matchingAgent[0]
  }

  function hasTurnError(projectId: number, agentId: string, entries: readonly ConsoleEntry[]): boolean {
    if (
      usageLimit.visible &&
      usageLimit.notice?.agent === agentId &&
      (usageLimit.notice.projectId === 0 || usageLimit.notice.projectId === projectId)
    ) {
      return true
    }
    const turnEntries = currentTurn(entries)
    const last = turnEntries[turnEntries.length - 1]
    return last?.kind === 'failed' || last?.kind === 'error'
  }

  function batchForLeader(
    projectId: number,
    leader: string,
    itemId: string | undefined,
  ): VokiaBatchProgress | undefined {
    let fallback: VokiaBatchProgress | undefined
    for (const batch of orchestration.batches.values()) {
      if (batch.projectId !== projectId || batch.leader !== leader || batch.done) continue
      if (itemId && batch.itemId && (batch.itemId === itemId || belongsToThread(batch.itemId, itemId))) {
        return batch
      }
      fallback ??= batch
    }
    return fallback
  }

  function waitingContextFor(
    projectId: number,
    agentId: string,
    itemId: string | undefined,
    turnState: ActiveTurn['state'],
  ): { waitDone?: number; waitTotal?: number; waitingNames?: string[] } {
    const batch = batchForLeader(projectId, agentId, itemId)
    if (batch) {
      const activeIds = batch.running.length > 0 ? batch.running : (batch.dispatched ?? [])
      return {
        waitDone: batch.returned,
        waitTotal: batch.total,
        waitingNames: activeIds.map((id) => roster.nameOf(id) || id),
      }
    }
    if (turnState === 'waiting' && projectId === projects.selected?.id) {
      const targets = feed.waitingFor(agentId)
      if (targets.length > 0) {
        return { waitingNames: targets.map((id) => roster.nameOf(id) || id) }
      }
    }
    return {}
  }

  function roomTurn(roomId: string, turn: PendingEphemeralTurn): ActiveTurn {
    const key = `room:${roomId}:${turn.targetAgentId}`
    const waitingPermission = feed.waitsPermission(roomId, turn)
    const pendingDecision = decisions.pending.find((decision) => decision.roomId === roomId)
    const state: ActiveTurn['state'] = waitingPermission || pendingDecision
      ? 'waiting'
      : turn.phase === 'sending'
        ? 'sending'
        : 'thinking'
    const partialText = turn.activity?.partialText
    const agentName = roster.nameOf(turn.targetAgentId) || turn.targetAgentName || turn.targetAgentId
    const since = turn.activityAt ?? turn.startedAt
    const stalledInfo = detectStalledCommand({
      working: state === 'thinking' || state === 'sending',
      entries: [],
      activity: turn.activity,
      now: now.value,
      since,
    })
    const visualState = resolveAgentVisualState({
      state,
      agentName,
      activity: turn.activity,
      needsPermission: waitingPermission,
      needsDecision: Boolean(pendingDecision),
      decisionKind: pendingDecision?.kind,
      stalled: stalledInfo !== null,
      stalledElapsedMs: stalledInfo?.elapsedMs,
      lastTextAt: lastTextAtFor(key, partialText),
      since: turn.startedAt,
      now: now.value,
    })
    const stepLabel = resolveTurnStatusText(visualState, t, {
      stepLabel: turn.activity?.currentStepLabel,
    })

    return {
      key,
      kind: 'ephemeral',
      agentId: turn.targetAgentId,
      agentName,
      projectId: ephemeral.rooms.find((entry) => entry.id === roomId)?.projectId ?? null,
      itemId: null,
      channelId: null,
      roomId,
      stepLabel,
      state,
      visualState,
    }
  }

  const turns = computed<ActiveTurn[]>(() => {
    const projectTurns: ActiveTurn[] = feed.running.map(({ projectId, agent, state, itemId, channelId }) => {
      const key = projectAgentKey(projectId, agent)
      const turnState: ActiveTurn['state'] = state === 'waiting' ? 'waiting' : state === 'sending' ? 'sending' : 'thinking'
      const activity = feed.liveActivityFor(agent, projectId)
      const since = feed.sinceFor(agent, projectId) ?? (projectId === projects.selected?.id ? feed.sinceOf(agent) : undefined)
      const consoleEntries = consoleStore.entries[key] ?? []
      const pendingDecision = pendingDecisionForProject(projectId, agent, itemId)
      const stalledInfo = detectStalledCommand({
        working: turnState === 'thinking' || turnState === 'sending',
        entries: consoleEntries,
        activity,
        now: now.value,
        since,
      })
      const waitingContext = waitingContextFor(projectId, agent, itemId, turnState)
      const agentName = roster.nameOf(agent) || agent
      const visualState = resolveAgentVisualState({
        paused: control.isPaused(agent, projectId),
        hasError: hasTurnError(projectId, agent, consoleEntries),
        needsPermission: pendingPermissionForProject(projectId, agent),
        needsDecision: Boolean(pendingDecision),
        decisionKind: pendingDecision?.kind,
        stalled: stalledInfo !== null,
        stalledElapsedMs: stalledInfo?.elapsedMs,
        state: turnState,
        agentName,
        activity,
        lastTextAt: lastTextAtFor(key, activity?.partialText),
        since,
        now: now.value,
        ...waitingContext,
      })
      const stepLabel = resolveTurnStatusText(visualState, t, {
        stepLabel: feed.stepLabelOf(agent, projectId),
      })
      return {
        key,
        kind: 'project',
        agentId: agent,
        agentName,
        projectId,
        itemId: itemId ?? null,
        channelId: channelId ?? null,
        roomId: null,
        stepLabel,
        state: turnState,
        visualState,
      }
    })

    const ephemeralTurns = Object.entries(ephemeral.pendingByRoom).flatMap(([roomId, pending]) =>
      speakingTurns(pending).map((turn) => roomTurn(roomId, turn)),
    )

    return [...projectTurns, ...ephemeralTurns]
  })

  watch(
    () => turns.value.map((turn) => turn.key).join('\0'),
    (joined, previous) => {
      if (joined && !previous) now.value = Date.now()
      const activeSet = new Set(joined ? joined.split('\0') : [])
      for (const key of textClocks.keys()) {
        if (!activeSet.has(key)) textClocks.delete(key)
      }
    },
  )

  useVisibleInterval(() => {
    if (feed.running.length > 0 || Object.keys(ephemeral.pendingByRoom).length > 0) {
      now.value = Date.now()
    }
  }, TURN_CLOCK_MS)

  const agents = computed(() => dedupeActiveAgents(turns.value, (id) => roster.profileOf(id)))
  const primaryStepLabel = computed(() => pickPrimaryStepLabel(turns.value))
  const count = computed(() => turns.value.length)

  return {
    turns,
    agents,
    primaryStepLabel,
    count,
  }
})
