import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import type { Attachment } from '../attachments/attachmentsApi'
import { hasBlockingDecisionForRequest, openDecisionIdsForRequest } from '../decisions/queueDecisionGuard'
import { useDecisions } from '../decisions/useDecisions'
import type { Agent } from './events'
import { DEFAULT_RECIPIENT, findNamedAgent } from './agents'
import { enqueueQueuedRequest, listQueuedRequests } from './queueApi'
import { createQueueActions } from './queueActions'
import { requestTarget } from './teamApi'
import { useAgentControl } from '../panel/useAgentControl'
import { fetchDbProblem } from '../projects/projectsApi'
import { useProjects } from '../projects/useProjects'
import { useRoster } from './useRoster'
import { askProjectNotice, noProjectNotice, resolveProject } from './projectResolution'
import { useConnection } from './useConnection'
import { projectAgentKey } from './projectAgentKey'
import { useFeed } from './useFeed'
import {
  createRequestQueueRunner,
  type QueuedRequest,
  type QuotedMessage,
  type RunResult,
  type SentRequestInfo,
} from './requestQueueRunner'

export type { QueueMove, QueueMoveScope, QueuedRequest, QuotedMessage, RunResult, SentRequestInfo } from './requestQueueRunner'

export const useRequests = defineStore('requests', () => {
  const roster = useRoster()
  const pendingMention = ref<Agent | null>(null)
  const pendingQuote = ref<QuotedMessage | null>(null)
  const queue = ref<QueuedRequest[]>([])
  const control = useAgentControl()
  const decisions = useDecisions()
  const projects = useProjects()
  const feed = useFeed()
  const connection = useConnection()
  const loaded = ref(false)

  const pushError = (message: string): void => {
    feed.feed.push({ type: 'error', message })
  }

  const runner = createRequestQueueRunner({
    queue,
    isLoaded: () => loaded.value,
    isPausesLoaded: () => feed.pausesLoaded,
    isDecisionsRestored: () => decisions.restored,
    isPaused: (agent, projectId) => control.isPaused(agent, projectId),
    isBlockedByDecision: (request) =>
      hasBlockingDecisionForRequest(
        decisions.pending,
        decisions.resolved,
        request,
        request.acknowledgedDecisionIds,
      ),
    activityOf: (request) => feed.activity[projectAgentKey(request.projectId, request.target ?? request.to)] ?? '',
    pushError,
  })
  const { startEdit, saveEdit, cancelEdit, moveQueued, removeQueued, cancelForItem } = createQueueActions({
    queue,
    runner,
    pushError,
  })

  feed.onRequestSettled(runner.applySettled)

  function requestMention(agent: Agent): void {
    pendingMention.value = agent
  }

  function takePendingMention(): Agent | null {
    const agent = pendingMention.value
    pendingMention.value = null
    return agent
  }

  function requestQuote(quote: QuotedMessage): void {
    pendingQuote.value = quote
  }

  function clearPendingQuote(): void {
    pendingQuote.value = null
  }

  function queuedFor(
    agent: Agent,
    projectId: number | null = projects.selected?.id ?? null,
  ): QueuedRequest[] {
    return queue.value.filter(
      (request) => request.to === agent && (projectId === null || request.projectId === projectId),
    )
  }

  async function load(): Promise<void> {
    if (loaded.value) return
    const persisted = await listQueuedRequests()
    const existingIds = new Set(queue.value.map((item) => item.id))
    const restored: QueuedRequest[] = []
    for (const item of persisted) {
      if (existingIds.has(item.id)) continue
      restored.push({
        id: item.id,
        text: item.text,
        to: item.to,
        projectId: item.projectId,
        channelId: item.channelId ?? undefined,
        itemId: item.itemId ?? undefined,
        attachments: item.attachments,
        attachmentItems: item.attachmentItems ? [...item.attachmentItems] : [],
        userAuthored: item.userAuthored,
        worktreePath: item.worktreePath ?? undefined,
        editing: false,
      })
    }
    queue.value = [...restored, ...queue.value]
    loaded.value = true
    runner.drain()
  }

  watch(
    [
      () => control.paused,
      () => feed.pausesLoaded,
      loaded,
      () => feed.activity,
      () => decisions.restored,
      () => decisions.pending,
      () => decisions.resolved,
    ],
    () => {
      if (queue.value.length > 0) runner.drain()
    },
    { deep: true },
  )

  function hasPendingWork(projectId: number): boolean {
    return (
      queue.value.some((request) => request.projectId === projectId) ||
      roster.agents.some((agent) => feed.projectsOf(agent.id).includes(projectId))
    )
  }

  async function notifyMissingProject(): Promise<void> {
    try {
      const problem = await fetchDbProblem()
      if (problem !== null) {
        feed.feed.push({ type: 'error', message: problem.reason })
        return
      }
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
      return
    }
    feed.notify(noProjectNotice())
  }

  async function targetProjectId(text: string, recipient: Agent): Promise<number | null> {
    const selected = projects.selected
    const resolution = resolveProject(text, projects.projects, selected?.id ?? null)
    if (resolution.kind === 'ask') {
      feed.notify(askProjectNotice())
      return null
    }
    if (resolution.kind === 'no-project') {
      await notifyMissingProject()
      return null
    }
    const { project } = resolution
    if (project.id === selected?.id) return project.id
    if (recipient === DEFAULT_RECIPIENT || (selected !== null && hasPendingWork(selected.id))) {
      return project.id
    }
    try {
      await projects.select(project.id)
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
      return null
    }
    await feed.restoreHistory()
    return project.id
  }

  let nextImmediateId = Date.now() * 1000

  async function send(
    text: string,
    to: Agent | null,
    options?: {
      projectId?: number
      channelId?: number
      itemId?: string
      attachments?: string[]
      attachmentItems?: Attachment[]
      attachmentsProjectId?: number | null
      userAuthored?: boolean
      worktreePath?: string
      force?: 'now' | 'queue'
      onQueued?: (id: number) => void
      onRejected?: () => void
      onSettled?: (result: RunResult) => void
      onEnqueued?: (info: SentRequestInfo) => void
    },
  ): Promise<boolean> {
    const attachments = options?.attachments ?? []
    if (text.trim() === '' && attachments.length === 0) return false
    if (!(await connection.confirmOnline())) return false
    const screenProjectId = projects.selected?.id
    const recipient = to ?? findNamedAgent(text) ?? DEFAULT_RECIPIENT
    const projectId = options?.projectId ?? (await targetProjectId(text, recipient))
    if (projectId === null) return false
    if (attachments.length > 0 && projectId !== options?.attachmentsProjectId) {
      feed.notify(t('team.requests.attachmentsOtherProject'))
      return false
    }
    const scopeProjectId = options?.projectId ?? screenProjectId
    const channelId = projectId === scopeProjectId ? options?.channelId : undefined
    const itemId = projectId === scopeProjectId ? options?.itemId : undefined
    const worktreePath = projectId === scopeProjectId ? options?.worktreePath : undefined

    if (options?.force === 'now') {
      const immediateId = nextImmediateId++
      const directRequest: QueuedRequest = {
        id: immediateId,
        text,
        to: recipient,
        projectId,
        channelId,
        itemId,
        attachments,
        userAuthored: options?.userAuthored,
        worktreePath,
        editing: false,
        onQueued: options?.onQueued,
        onRejected: options?.onRejected,
        onSettled: options?.onSettled,
      }
      options?.onEnqueued?.({ id: immediateId, to: recipient, projectId, channelId, itemId, ahead: 0, dispatched: true })
      runner.dispatchDirect(directRequest, true)
      return true
    }

    const paused = control.isPaused(recipient, projectId)
    const waitingBefore = runner.waitingCountBefore(projectId, recipient, itemId, channelId)
    const runningHere = runner.hasRunningLane(projectId, recipient, itemId, channelId)
    const target = await requestTarget(projectId, recipient, itemId, channelId).catch(() => null)
    const targetBusy = (target?.busy ?? false) && !runningHere
    const ahead = paused ? null : (runningHere ? 1 : 0) + waitingBefore + (targetBusy ? 1 : 0)
    // Agente livre e sem fila na frente: envia direto (mesmo comportamento do compositor da thread).
    if (ahead === 0 && options?.force !== 'queue') {
      const immediateId = nextImmediateId++
      const directRequest: QueuedRequest = {
        id: immediateId,
        text,
        to: recipient,
        projectId,
        channelId,
        itemId,
        attachments,
        userAuthored: options?.userAuthored,
        worktreePath,
        target: target?.agent,
        editing: false,
        onQueued: options?.onQueued,
        onRejected: options?.onRejected,
        onSettled: options?.onSettled,
      }
      options?.onEnqueued?.({ id: immediateId, to: recipient, projectId, channelId, itemId, ahead: 0, dispatched: true })
      runner.dispatchDirect(directRequest, false)
      return true
    }
    const acknowledgedDecisionIds = openDecisionIdsForRequest(decisions.pending, decisions.resolved, {
      projectId,
      to: recipient,
      target: target?.agent,
      itemId,
      channelId,
    })
    const record = await enqueueQueuedRequest({
      projectId,
      to: recipient,
      text,
      channelId,
      itemId,
      attachments,
      userAuthored: options?.userAuthored,
      worktreePath,
    })
    const id = record.id
    queue.value.push({
      id,
      text,
      to: recipient,
      projectId,
      channelId,
      itemId,
      attachments,
      attachmentItems: options?.attachmentItems ? [...options.attachmentItems] : undefined,
      userAuthored: options?.userAuthored,
      worktreePath,
      target: target?.agent,
      editing: false,
      immediate: ahead === 0,
      acknowledgedDecisionIds,
      onQueued: options?.onQueued,
      onRejected: options?.onRejected,
      onSettled: options?.onSettled,
    })
    runner.drain()
    options?.onEnqueued?.({ id, to: recipient, projectId, channelId, itemId, ahead, dispatched: ahead === 0 })
    return true
  }

  const projectQueue = computed(() => {
    const projectId = projects.selected?.id
    return projectId === undefined ? [] : queue.value.filter((request) => request.projectId === projectId)
  })

  const editingRequest = computed(() => queue.value.find((request) => request.editing) ?? null)

  return {
    pendingMention,
    pendingQuote,
    queue,
    projectQueue,
    editingRequest,
    queuedFor,
    requestMention,
    takePendingMention,
    requestQuote,
    clearPendingQuote,
    load,
    send,
    startEdit,
    saveEdit,
    cancelEdit,
    moveQueued,
    sendNow: runner.sendNow,
    removeQueued,
    cancelForItem,
  }
})
