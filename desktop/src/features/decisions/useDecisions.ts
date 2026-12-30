import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { t } from '../../i18n'
import { useBalloons } from '../balloon/useBalloons'
import { useProjects } from '../projects/useProjects'
import type { Agent, DecisionQuestion, VokiaDecision, VokiaDecisionResolved } from '../team/events'
import { answerDecision, dismissDecision } from '../team/teamApi'
import { listAnsweredDecisions, listPendingDecisions, type AnsweredDecision } from '../team/taskCard/taskCardApi'
import { useFeed } from '../team/useFeed'
import { useLogs } from '../team/useLogs'
import { startDecisionReplyTurn } from '../workHub/ephemeral/decisionReplyTurn'
import { UNDO_WINDOW_MS, type CardKind, type RoundAnswer } from './decisionCopy'

export interface PanelCard {
  key: string
  kind: CardKind
  agent: Agent
  title: string
  detail: string
  options: string[]
  questions: DecisionQuestion[]
  decisionId: number | null
  permissionId: string | null
  itemId: string | null
  channelId: number | null
  projectId: number | null
  roomId?: string | null
}

export interface ResolvedEntry {
  key: string
  message: string
  decisionId: number | null
  sent: boolean
  answer: string | null
  card?: PanelCard
  inPanel?: boolean
}

interface Awaiting {
  decision: VokiaDecision
  answer: string | null
  // Sem prazo quando a resposta segue na hora, sem janela para desfazer.
  timer?: ReturnType<typeof setTimeout>
}

export interface RoundDraft {
  step: number
  answers: RoundAnswer[]
}

export interface AnswerLogEntry {
  decisionId: number
  text: string
  kind: 'answered' | 'undone'
}

const ANSWER_LOG_LIMIT = 200

export const useDecisions = defineStore('decisions', () => {
  const feed = useFeed()
  const balloons = useBalloons()
  const projects = useProjects()
  const logs = useLogs()
  const pending = ref<VokiaDecision[]>([])
  const resolved = ref<ResolvedEntry[]>([])
  const createdAt = ref<Record<number, number>>({})
  const answerLog = ref<AnswerLogEntry[]>([])
  // Contador total de entradas: o observador do log usa a diferença dele, pois o array é aparado.
  const answerLogTotal = ref(0)
  const open = ref(false)
  const restored = ref(false)
  const awaiting = new Map<number, Awaiting>()
  // O cartão desmonta ao fechar o painel ou trocar de tela; o que já foi respondido da rodada fica aqui.
  const roundDrafts = new Map<number, RoundDraft>()
  const alertIds = new Map<number, string>()

  function belongsToSelectedProject(projectId: number | null): boolean {
    return projectId === null || projectId === (projects.selected?.id ?? null)
  }

  function toPanelCard(decision: VokiaDecision): PanelCard {
    return {
      key: `decisao-${decision.id}`,
      kind: decision.kind,
      agent: decision.agent,
      title: decision.title,
      detail: decision.detail,
      options: decision.options,
      questions: decision.questions ?? [],
      decisionId: decision.id,
      permissionId: null,
      itemId: decision.itemId ?? null,
      channelId: decision.channelId ?? null,
      projectId: decision.projectId,
      roomId: decision.roomId ?? null,
    }
  }

  function toAnsweredEntry(decision: AnsweredDecision): ResolvedEntry {
    return {
      key: `decisao-${decision.id}`,
      message: decision.answer,
      decisionId: decision.id,
      sent: true,
      answer: decision.answer,
      inPanel: false,
      card: {
        key: `decisao-${decision.id}`,
        kind: decision.kind,
        agent: decision.agent,
        title: decision.title,
        detail: decision.detail,
        options: decision.options,
        questions: decision.questions,
        decisionId: decision.id,
        permissionId: null,
        itemId: decision.itemId,
        channelId: decision.channelId,
        projectId: decision.projectId,
      },
    }
  }

  const cards = computed<PanelCard[]>(() => [
    ...feed.projectPermissions.map((permission) => ({
      key: `permissao-${permission.id}`,
      kind: 'permissao' as const,
      agent: permission.agent,
      title: permission.tool,
      detail: permission.detail,
      options: [],
      questions: [],
      decisionId: null,
      permissionId: permission.id,
      itemId: permission.itemId ?? null,
      channelId: permission.channelId ?? null,
      projectId: null,
      roomId: permission.roomId ?? null,
    })),
    ...pending.value
      .filter((decision) => belongsToSelectedProject(decision.projectId))
      .map(toPanelCard),
  ])
  const pendingCount = computed(() => cards.value.length)

  function apply(event: VokiaDecision): void {
    if (createdAt.value[event.id] === undefined) {
      createdAt.value[event.id] = Date.now()
    }
    const existingIndex = pending.value.findIndex((decision) => decision.id === event.id)
    if (existingIndex >= 0) {
      // Decisão agrupada (múltiplas perguntas) reutiliza o mesmo id: atualiza o cartão no lugar sem duplicar.
      pending.value.splice(existingIndex, 1, event)
      return
    }
    pending.value.push(event)
    if (belongsToSelectedProject(event.projectId)) {
      logs.recordDecision(event)
    }
    // Com o painel aberto a decisão já está à vista.
    if (!open.value && belongsToSelectedProject(event.projectId)) {
      alertIds.set(event.id, balloons.alert(t('decisions.pendingTitle'), event.title, 'conversa', { log: false }))
    }
  }

  // O balão fica por cima dos botões do cartão: com a decisão à vista ou já resolvida, ele só atrapalha.
  function dismissAlert(id: number): void {
    const alertId = alertIds.get(id)
    if (alertId === undefined) return
    alertIds.delete(id)
    balloons.dismiss(alertId, false)
  }

  watch(pending, (current) => {
    const open = new Set(current.map((decision) => decision.id))
    for (const id of [...alertIds.keys()]) if (!open.has(id)) dismissAlert(id)
  })

  // Decisão respondida é histórico da conversa: volta do banco com o horário original.
  function restoreAnsweredDecisions(answered: AnsweredDecision[]): void {
    const known = new Set(resolved.value.map((entry) => entry.decisionId))
    for (const decision of answered) {
      if (known.has(decision.id)) continue
      createdAt.value[decision.id] = decision.createdAt
      resolved.value.push(toAnsweredEntry(decision))
    }
  }

  // Decisões gravadas antes de o app fechar voltam sem balão: o usuário já foi avisado quando foram pedidas.
  async function restore(): Promise<void> {
    try {
      const [stored, answered] = await Promise.all([listPendingDecisions(), listAnsweredDecisions()])
      restoreAnsweredDecisions(answered)
      const fallbackTime = Date.now()
      for (const decision of stored) {
        if (createdAt.value[decision.id] === undefined) {
          createdAt.value[decision.id] = fallbackTime
        }
      }
      const known = new Set(pending.value.map((decision) => decision.id))
      pending.value = [...pending.value, ...stored.filter((decision) => !known.has(decision.id))].sort((a, b) => a.id - b.id)
    } catch (error) {
      feed.feed.push({ type: 'error', message: t('decisions.restoreError', { error: String(error) }) })
    } finally {
      restored.value = true
    }
  }

  function logAnswer(entry: AnswerLogEntry): void {
    answerLog.value = [...answerLog.value, entry].slice(-ANSWER_LOG_LIMIT)
    answerLogTotal.value += 1
  }

  function answer(id: number, text: string, message: string): void {
    const decision = pending.value.find((candidate) => candidate.id === id)
    if (decision === undefined) {
      return
    }
    pending.value = pending.value.filter((candidate) => candidate.id !== id)
    resolved.value.push({
      key: `decisao-${id}`,
      message,
      decisionId: id,
      sent: false,
      answer: text,
      card: toPanelCard(decision),
      inPanel: true,
    })
    logAnswer({ decisionId: id, text, kind: 'answered' })
    logs.recordDecisionAnswer(id, text)
    // Numa thread avulsa a resposta é uma mensagem como as outras: sai na hora.
    const immediate = decision.kind === 'consentimento' || Boolean(decision.roomId)
    awaiting.set(id, { decision, answer: text, timer: immediate ? undefined : setTimeout(() => void send(id), UNDO_WINDOW_MS) })
    if (immediate) void send(id)
  }

  function dismiss(id: number, message = t('decisions.dismissedDefault')): void {
    const decision = pending.value.find((candidate) => candidate.id === id)
    if (decision === undefined) {
      return
    }
    pending.value = pending.value.filter((candidate) => candidate.id !== id)
    resolved.value.push({
      key: `decisao-${id}`,
      message,
      decisionId: id,
      sent: false,
      answer: null,
      card: toPanelCard(decision),
      inPanel: true,
    })
    logAnswer({ decisionId: id, text: '', kind: 'answered' })
    logs.markRead(`decision:${id}`)
    awaiting.set(id, { decision, answer: null, timer: setTimeout(() => void send(id), UNDO_WINDOW_MS) })
  }

  function flush(id: number): void {
    const entry = awaiting.get(id)
    if (entry === undefined) return
    clearTimeout(entry.timer)
    void send(id)
  }

  async function send(id: number): Promise<void> {
    const entry = awaiting.get(id)
    if (entry === undefined) {
      return
    }
    awaiting.delete(id)
    roundDrafts.delete(id)
    const record = resolved.value.find((candidate) => candidate.decisionId === id)
    if (record !== undefined) {
      record.sent = true
    }
    const abortReply = entry.answer === null ? null : startDecisionReplyTurn(entry.decision, entry.answer)
    try {
      if (entry.answer === null) {
        await dismissDecision(id)
      } else {
        await answerDecision(id, entry.answer, entry.decision.roomId ?? null)
      }
    } catch (error) {
      feed.feed.push({ type: 'error', message: String(error) })
      abortReply?.(String(error))
      await reopenIfStillPending(entry.decision)
    }
  }

  function reopen(decision: VokiaDecision): void {
    resolved.value = resolved.value.filter((candidate) => candidate.decisionId !== decision.id)
    pending.value = [...pending.value, decision].sort((a, b) => a.id - b.id)
    logAnswer({ decisionId: decision.id, text: '', kind: 'undone' })
    logs.recordDecisionUndone(decision.id)
  }

  // O backend pode recusar a resposta sem fechar a decisão: o cartão volta para tentar de novo.
  async function reopenIfStillPending(decision: VokiaDecision): Promise<void> {
    try {
      const stored = await listPendingDecisions()
      if (stored.some((candidate) => candidate.id === decision.id)) reopen(decision)
    } catch (error) {
      feed.feed.push({ type: 'error', message: t('decisions.restoreError', { error: String(error) }) })
    }
  }

  function undo(id: number): void {
    const entry = awaiting.get(id)
    if (entry === undefined) {
      return
    }
    clearTimeout(entry.timer)
    awaiting.delete(id)
    reopen(entry.decision)
  }

  function answerPermission(id: string, allow: boolean, message: string, always = false): void {
    void feed.decidePermission(id, allow, always)
    resolved.value.push({ key: `permissao-${id}`, message, decisionId: null, sent: true, answer: message })
  }

  // Limpar a conversa apaga o histórico respondido que ela mostrava; decisão aberta continua pendente.
  function forgetResolved(matches: (card: PanelCard) => boolean): void {
    resolved.value = resolved.value.filter((entry) => !(entry.sent && entry.card !== undefined && matches(entry.card)))
  }

  function setOpen(next: boolean): void {
    open.value = next
    balloons.setPanelOpen(next)
    if (!next) {
      for (const entry of resolved.value) {
        if (entry.sent) entry.inPanel = false
      }
      resolved.value = resolved.value.filter((entry) => !entry.sent || entry.card !== undefined)
    }
  }

  function toggle(): void {
    setOpen(!open.value)
  }

  function stop(): void {
    for (const entry of awaiting.values()) {
      clearTimeout(entry.timer)
    }
    awaiting.clear()
  }

  function resolveExternal(event: VokiaDecisionResolved): void {
    const decision = pending.value.find((candidate) => candidate.id === event.id)
    if (decision === undefined) return
    roundDrafts.delete(event.id)
    pending.value = pending.value.filter((candidate) => candidate.id !== event.id)
    const answerText = event.answer ?? null
    if (!resolved.value.some((entry) => entry.decisionId === event.id)) {
      resolved.value.push({
        key: `decisao-${event.id}`,
        message: answerText ?? t('decisions.dismissedDefault'),
        decisionId: event.id,
        sent: true,
        answer: answerText,
        card: toPanelCard(decision),
        inPanel: false,
      })
    }
    logs.markRead(`decision:${event.id}`)
  }

  return { pending, resolved, restored, createdAt, answerLog, answerLogTotal, roundDrafts, cards, pendingCount, open, apply, dismissAlert, resolveExternal, restore, answer, dismiss, flush, undo, answerPermission, forgetResolved, setOpen, toggle, stop }
})

export function registerDecisionEvents(): void {
  onEvent('decision', (event) => useDecisions().apply(event))
  onEvent('decision-resolved', (event) => useDecisions().resolveExternal(event))
}
