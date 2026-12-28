import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import type { Agent, VokiaRequestSettled } from './events'
import { DEFAULT_RECIPIENT, findNamedAgent } from './agents'
import {
  enqueueQueuedRequest,
  listQueuedRequests,
  moveQueuedRequest,
  removeQueuedRequest,
  requestTarget,
  sendRequest,
  updateQueuedRequest,
  type RequestOutcome,
} from './teamApi'
import { useAgentControl } from '../panel/useAgentControl'
import { fetchDbProblem } from '../projects/projectsApi'
import { useProjects } from '../projects/useProjects'
import { useRoster } from './useRoster'
import { askProjectNotice, noProjectNotice, resolveProject } from './projectResolution'
import { useConnection } from './useConnection'
import { useFeed } from './useFeed'

// 'started', 'queued' e 'steered' não são desfechos finais: o pedido segue em paralelo/turno ou aguarda request-settled.
export type RunResult = Exclude<RequestOutcome, 'started' | 'queued' | 'steered'> | 'cancelled'

export interface QueuedRequest {
  id: number
  text: string
  to: Agent
  projectId: number
  channelId?: number
  itemId?: string
  attachments: string[]
  // Texto digitado pelo usuário: o backend o grava literal no card que o turno criar ou atualizar.
  userAuthored?: boolean
  // Worktree escolhido no composer; vazio é a pasta padrão, ausente mantém o da conversa.
  worktreePath?: string
  // Instância que vai atender (ex.: a réplica que já executa o card); some da tela quando o pedido sai da fila.
  target?: Agent
  editing: boolean
  onQueued?: (id: number) => void
  onRejected?: () => void
  onSettled?: (result: RunResult) => void
}

export interface SentRequestInfo {
  id: number
  to: Agent
  projectId: number
  channelId?: number
  itemId?: string
  ahead: number | null
  dispatched: boolean
}

export type QueueMove = 'up' | 'down'

// Rede de segurança: o estado ocioso do agente pode chegar antes de o backend liberar a fila da instância.
const BUSY_RECHECK_MS = 3000

export interface QuotedMessage {
  author: string
  text: string
  itemId?: string
}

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
  // Uma raia por (projeto, agente): agentes e projetos distintos rodam em paralelo sem bloquear uns aos outros.
  const drainingLanes = new Set<string>()
  const inFlightByLane = new Map<string, QueuedRequest>()
  const inFlightIds = new Set<number>()
  const laneKey = (projectId: number, to: Agent): string => `${projectId}:${to}`
  const recheckTimers = new Map<string, ReturnType<typeof setTimeout>>()
  // Callbacks de pedidos com onSettled, por id, até o término (resposta do comando ou evento request-settled).
  const waiting = new Map<number, (result: RunResult) => void>()

  function applySettled(event: VokiaRequestSettled): void {
    const settle = waiting.get(event.runId)
    waiting.delete(event.runId)
    if (settle !== undefined) runCallback(() => settle(event.outcome))
  }

  feed.onRequestSettled(applySettled)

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
    if (agent === DEFAULT_RECIPIENT) {
      return []
    }
    return queue.value.filter(
      (request) => request.to === agent && (projectId === null || request.projectId === projectId),
    )
  }

  // Um callback que lança não pode parar a fila nem o laço de eventos: o erro vai ao feed e o fluxo segue.
  function runCallback(callback: () => void): void {
    try {
      callback()
    } catch (error) {
      feed.feed.push({ type: 'error', message: t('team.requests.updateError', { error: String(error) }) })
    }
  }

  // O callback é registrado antes do envio: o evento request-settled pode chegar antes da resposta do comando.
  async function dispatch(request: QueuedRequest, steer = false): Promise<void> {
    if (request.onSettled !== undefined) {
      waiting.set(request.id, request.onSettled)
    }
    let result: RunResult = 'failed'
    try {
      const outcome = await sendRequest(
        request.text,
        request.to,
        request.projectId,
        request.onSettled !== undefined ? request.id : undefined,
        request.itemId,
        request.channelId,
        request.attachments,
        steer,
        request.userAuthored,
        request.worktreePath,
      )
      if (outcome === 'queued' || outcome === 'started') {
        if (outcome === 'queued' && (request.onSettled === undefined || waiting.has(request.id))) {
          runCallback(() => request.onQueued?.(request.id))
        }
        return
      }
      if (outcome === 'steered') {
        waiting.delete(request.id)
        return
      }
      result = outcome
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
      runCallback(() => request.onRejected?.())
    }
    const settle = waiting.get(request.id)
    waiting.delete(request.id)
    if (settle !== undefined) runCallback(() => settle(result))
  }

  function isDispatchable(request: QueuedRequest): boolean {
    return !request.editing && !control.isPaused(request.to, request.projectId)
  }

  function scheduleRecheck(lane: string): void {
    if (recheckTimers.has(lane)) return
    recheckTimers.set(
      lane,
      setTimeout(() => {
        recheckTimers.delete(lane)
        void drainLane(lane)
      }, BUSY_RECHECK_MS),
    )
  }

  // Sem resposta do backend o pedido segue: o próprio send_request enfileira se a instância estiver ocupada.
  async function targetIsBusy(request: QueuedRequest): Promise<boolean> {
    try {
      const target = await requestTarget(request.projectId, request.to, request.itemId)
      request.target = target.agent
      return target.busy
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
      return false
    }
  }

  function laneHead(lane: string): QueuedRequest | undefined {
    return queue.value.find(
      (request) => laneKey(request.projectId, request.to) === lane && isDispatchable(request) && !inFlightIds.has(request.id),
    )
  }

  function removeDispatched(id: number): void {
    const index = queue.value.findIndex((request) => request.id === id)
    if (index !== -1) queue.value.splice(index, 1)
    void removeQueuedRequest(id).catch((error) => {
      feed.feed.push({ type: 'error', message: t('team.requests.removeError', { error: String(error) }) })
    })
  }

  async function drainLane(lane: string): Promise<void> {
    if (drainingLanes.has(lane) || !feed.pausesLoaded || !loaded.value) {
      return
    }
    drainingLanes.add(lane)
    try {
      for (;;) {
        const candidate = laneHead(lane)
        if (candidate === undefined) {
          break
        }
        // Instância ocupada: o pedido fica visível como pendente, em vez de sumir na fila interna do backend.
        if (await targetIsBusy(candidate)) {
          scheduleRecheck(lane)
          break
        }
        // A checagem é assíncrona: nesse meio-tempo o pedido pode ter sido editado, removido ou enviado agora.
        const head = laneHead(lane)
        if (head !== candidate) {
          continue
        }
        // Remove da fila e do SQLite ao iniciar o envio (send_request sem onSettled só responde ao fim do turno).
        removeDispatched(head.id)
        inFlightIds.add(head.id)
        inFlightByLane.set(lane, head)
        try {
          await dispatch(head)
        } finally {
          inFlightIds.delete(head.id)
          inFlightByLane.delete(lane)
        }
      }
    } finally {
      drainingLanes.delete(lane)
    }
  }

  function drain(): void {
    if (!feed.pausesLoaded || !loaded.value) {
      return
    }
    const lanes = new Set<string>()
    for (const request of queue.value) {
      if (isDispatchable(request)) {
        lanes.add(laneKey(request.projectId, request.to))
      }
    }
    for (const lane of lanes) {
      if (!drainingLanes.has(lane)) {
        void drainLane(lane)
      }
    }
  }

  async function load(): Promise<void> {
    if (loaded.value) {
      return
    }
    const persisted = await listQueuedRequests()
    const existingIds = new Set(queue.value.map((item) => item.id))
    const restored: QueuedRequest[] = []
    for (const item of persisted) {
      if (existingIds.has(item.id)) {
        continue
      }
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
    void drain()
  }

  watch(
    [() => control.paused, () => feed.pausesLoaded, loaded, () => Object.keys(feed.activity).length],
    () => {
      if (queue.value.length > 0) void drain()
    },
  )

  function startEdit(id: number): boolean {
    if (inFlightIds.has(id)) {
      return false
    }
    const target = queue.value.find((request) => request.id === id)
    if (target === undefined) {
      return false
    }
    for (const request of queue.value) {
      request.editing = request.id === id
    }
    void drain()
    return true
  }

  function saveEdit(id: number, text: string): boolean {
    if (inFlightIds.has(id)) {
      return false
    }
    const target = queue.value.find((request) => request.id === id)
    if (target === undefined || (text.trim() === '' && target.attachments.length === 0)) {
      return false
    }
    target.text = text
    target.editing = false
    void updateQueuedRequest(id, text).catch((error) => {
      feed.feed.push({ type: 'error', message: t('team.requests.saveEditError', { error: String(error) }) })
    })
    void drain()
    return true
  }

  function cancelEdit(id: number): void {
    if (inFlightIds.has(id)) {
      return
    }
    const target = queue.value.find((request) => request.id === id)
    if (target !== undefined) {
      target.editing = false
    }
    void drain()
  }

  function moveQueued(id: number, move: QueueMove): void {
    if (inFlightIds.has(id)) {
      return
    }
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
    void drain()
  }

  // Fura a fila: corrige o turno ativo da instância quando o provedor aceita, senão entra como o próximo dela.
  function sendNow(id: number): void {
    if (inFlightIds.has(id)) {
      return
    }
    const request = queue.value.find((entry) => entry.id === id)
    if (request === undefined) {
      return
    }
    const lane = laneKey(request.projectId, request.to)
    const sending = { ...request, editing: false }
    inFlightIds.add(id)
    inFlightByLane.set(lane, sending)
    removeDispatched(id)
    void dispatch(sending, true).finally(() => {
      inFlightIds.delete(id)
      if (inFlightByLane.get(lane)?.id === sending.id) {
        inFlightByLane.delete(lane)
      }
      void drain()
    })
  }

  function removeQueued(id: number): void {
    if (inFlightIds.has(id)) {
      return
    }
    const index = queue.value.findIndex((request) => request.id === id)
    if (index !== -1) {
      const cancelled = queue.value[index]
      if (cancelled?.onSettled !== undefined) {
        const settle = cancelled.onSettled
        runCallback(() => settle('cancelled'))
      }
      queue.value.splice(index, 1)
      void removeQueuedRequest(id).catch((error) => {
        feed.feed.push({ type: 'error', message: t('team.requests.removeQueueError', { error: String(error) }) })
      })
    }
    void drain()
  }

  function cancelForItem(projectId: number, itemId: string): boolean {
    const matching = queue.value.filter(
      (request) => request.projectId === projectId && request.itemId === itemId && !inFlightIds.has(request.id),
    )
    for (const request of matching) {
      removeQueued(request.id)
    }
    return matching.length > 0
  }

  function hasPendingWork(projectId: number): boolean {
    return (
      queue.value.some((request) => request.projectId === projectId) ||
      roster.agents.some((agent) => feed.projectsOf(agent.id).includes(projectId))
    )
  }

  // Sem projeto porque o banco não abriu, o motivo do banco é o que o usuário precisa ver.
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
    if (project.id === selected?.id) {
      return project.id
    }
    // Ember ou envio para outro projeto com trabalho em andamento segue direto em paralelo sem bloquear o usuário.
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

  // IDs imediatos são inteiros positivos altos para nunca colidir com os IDs do SQLite nem violar u64 no backend.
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
    if (text.trim() === '' && attachments.length === 0) {
      return false
    }
    if (!(await connection.confirmOnline())) {
      return false
    }
    const screenProjectId = projects.selected?.id
    const recipient = to ?? findNamedAgent(text) ?? DEFAULT_RECIPIENT
    const projectId = options?.projectId ?? (await targetProjectId(text, recipient))
    if (projectId === null) {
      return false
    }
    if (attachments.length > 0 && projectId !== options?.attachmentsProjectId) {
      feed.notify(t('team.requests.attachmentsOtherProject'))
      return false
    }
    // Canal e card valem no projeto informado junto deles ou, sem ele, no da tela; texto que aponta outro projeto vai sem canal.
    const scopeProjectId = options?.projectId ?? screenProjectId
    const channelId = projectId === scopeProjectId ? options?.channelId : undefined
    const itemId = projectId === scopeProjectId ? options?.itemId : undefined
    const worktreePath = projectId === scopeProjectId ? options?.worktreePath : undefined

    // Ember nunca entra em fila; e mensagens com force === 'now' furam a fila e entram imediatamente (steer).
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
      options?.onEnqueued?.({
        id: immediateId,
        to: recipient,
        projectId,
        channelId,
        itemId,
        ahead: 0,
        dispatched: true,
      })
      void dispatch(directRequest, options?.force === 'now')
      return true
    }

    const paused = control.isPaused(recipient, projectId)
    const waitingBefore = queue.value.filter(
      (request) =>
        request.projectId === projectId &&
        request.to === recipient &&
        isDispatchable(request) &&
        !inFlightIds.has(request.id),
    ).length
    const runningHere = inFlightByLane.has(laneKey(projectId, recipient))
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
    void drain()
    options?.onEnqueued?.({
      id,
      to: recipient,
      projectId,
      channelId,
      itemId,
      ahead,
      // A drenagem confere a instância de forma assíncrona: sem ninguém à frente, o pedido sai em seguida.
      dispatched: ahead === 0,
    })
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
    sendNow,
    removeQueued,
    cancelForItem,
  }
})
