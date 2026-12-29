import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import type { Agent } from './events'
import { DEFAULT_RECIPIENT, findNamedAgent } from './agents'
import {
  enqueueQueuedRequest,
  listQueuedRequests,
  moveQueuedRequest,
  removeQueuedRequest,
  requestTarget,
  updateQueuedRequest,
} from './teamApi'
import { useAgentControl } from '../panel/useAgentControl'
import { fetchDbProblem } from '../projects/projectsApi'
import { useProjects } from '../projects/useProjects'
import { useRoster } from './useRoster'
import { askProjectNotice, noProjectNotice, resolveProject } from './projectResolution'
import { useConnection } from './useConnection'
import { useFeed } from './useFeed'
import {
  createRequestQueueRunner,
  type QueueMove,
  type QueuedRequest,
  type QuotedMessage,
  type RunResult,
  type SentRequestInfo,
} from './requestQueueRunner'

export type { QueueMove, QueuedRequest, QuotedMessage, RunResult, SentRequestInfo } from './requestQueueRunner'

export const useRequests = defineStore('requests', () => {
  const roster = useRoster()
  const pendingMention = ref<Agent | null>(null)
  const pendingQuote = ref<QuotedMessage | null>(null)
  const queue = ref<QueuedRequest[]>([])
  const control = useAgentControl()
  const projects = useProjects()
  const feed = useFeed()
  const connection = useConnection()
  const loaded = ref(false)

  const runner = createRequestQueueRunner({
    queue,
    isLoaded: () => loaded.value,
    isPausesLoaded: () => feed.pausesLoaded,
    isPaused: (agent, projectId) => control.isPaused(agent, projectId),
    pushError: (message) => feed.feed.push({ type: 'error', message }),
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
    if (agent === DEFAULT_RECIPIENT) return []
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
      if (item.to === DEFAULT_RECIPIENT) {
        void removeQueuedRequest(item.id).catch(() => {})
        continue
      }
      restored.push({
        id: item.id,
        text: item.text,
        to: item.to,
        projectId: item.projectId,
        channelId: item.channelId ?? undefined,
        itemId: item.itemId ?? undefined,
        attachments: item.attachments,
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
    [() => control.paused, () => feed.pausesLoaded, loaded, () => Object.keys(feed.activity).length],
    () => {
      if (queue.value.length > 0) runner.drain()
    },
  )

  function startEdit(id: number): boolean {
    if (runner.isInFlight(id)) return false
    const target = queue.value.find((request) => request.id === id)
    if (target === undefined) return false
    for (const request of queue.value) {
      request.editing = request.id === id
    }
    runner.drain()
    return true
  }

  function saveEdit(id: number, text: string): boolean {
    if (runner.isInFlight(id)) return false
    const target = queue.value.find((request) => request.id === id)
    if (target === undefined || (text.trim() === '' && target.attachments.length === 0)) {
      return false
    }
    target.text = text
    target.editing = false
    void updateQueuedRequest(id, text).catch((error) => {
      feed.feed.push({ type: 'error', message: t('team.requests.saveEditError', { error: String(error) }) })
    })
    runner.drain()
    return true
  }

  function cancelEdit(id: number): void {
    if (runner.isInFlight(id)) return
    const target = queue.value.find((request) => request.id === id)
    if (target !== undefined) target.editing = false
    runner.drain()
  }

  function moveQueued(id: number, move: QueueMove): void {
    if (runner.isInFlight(id)) return
    const index = queue.value.findIndex((request) => request.id === id)
    const neighbor = move === 'up' ? index - 1 : index + 1
    if (index !== -1 && neighbor >= 0 && neighbor < queue.value.length) {
      const moved = queue.value[index]!
      queue.value[index] = queue.value[neighbor]!
      queue.value[neighbor] = moved
      void moveQueuedRequest(id, move).catch((error) => {
        feed.feed.push({ type: 'error', message: t('team.requests.reorderError', { error: String(error) }) })
      })
    }
    runner.drain()
  }

  function removeQueued(id: number): void {
    if (runner.isInFlight(id)) return
    const index = queue.value.findIndex((request) => request.id === id)
    if (index !== -1) {
      const cancelled = queue.value[index]
      if (cancelled?.onSettled !== undefined) {
        const settle = cancelled.onSettled
        runner.runCallback(() => settle('cancelled'))
      }
      queue.value.splice(index, 1)
      void removeQueuedRequest(id).catch((error) => {
        feed.feed.push({ type: 'error', message: t('team.requests.removeQueueError', { error: String(error) }) })
      })
    }
    runner.drain()
  }

  function cancelForItem(projectId: number, itemId: string): boolean {
    const matching = queue.value.filter(
      (request) => request.projectId === projectId && request.itemId === itemId && !runner.isInFlight(request.id),
    )
    for (const request of matching) removeQueued(request.id)
    return matching.length > 0
  }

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

    if (recipient === DEFAULT_RECIPIENT || options?.force === 'now') {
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
      void runner.dispatch(directRequest, options?.force === 'now')
      return true
    }

    const paused = control.isPaused(recipient, projectId)
    const waitingBefore = runner.waitingCountBefore(projectId, recipient)
    const runningHere = runner.hasRunningLane(projectId, recipient)
    const target = await requestTarget(projectId, recipient, itemId).catch(() => null)
    const targetBusy = (target?.busy ?? false) && !runningHere
    const ahead = paused ? null : (runningHere ? 1 : 0) + waitingBefore + (targetBusy ? 1 : 0)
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
      userAuthored: options?.userAuthored,
      worktreePath,
      target: target?.agent,
      editing: false,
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

  return {
    pendingMention,
    pendingQuote,
    queue,
    projectQueue,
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
