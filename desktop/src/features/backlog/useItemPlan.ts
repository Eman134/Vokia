import { nextTick, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { i18n, t } from '../../i18n'
import type { Agent } from '../team/events'
import { useRequests, type RunResult } from '../team/useRequests'
import { useProjects } from '../projects/useProjects'
import { useDecisions } from '../decisions/useDecisions'
import { agentName, DEFAULT_RECIPIENT } from '../team/agents'
import { useBalloons } from '../balloon/useBalloons'
import { useFeed } from '../team/useFeed'
import { importPlan, updateItemPlan, type PlanArtifactDetail } from '../artifacts/artifactApi'
import { createBacklogItem, EMPTY_PLAN_STATE, type ItemPlanEntry, type ItemPlanInput } from './backlogApi'
import {
  DECISION_QUESTION_PREFIX,
  DEFAULT_COLUMN,
  ORIGIN_USER,
  READY_COLUMN,
  type TaskCardAction,
  type BacklogItem,
  type BacklogState,
  type TaskExecutionStyle,
} from './backlogTypes'
import { useBacklog } from './useBacklog'
import { useTriage } from './useTriage'
import { linkedPlanLine, PLAN_LINE_SEPARATOR } from './planLine'
import {
  buildAdjustPrompt,
  buildImportPrompt,
  buildPlanPrompt,
  isFinalReply,
  parseProposal,
  type ParsedProposal,
} from './planProposal'

export type PlanTab = 'vincular' | 'pedir'
export type PlanDepth = 'rapido' | 'completo'
export type PlanDetailLevel = 'basico' | 'medio' | 'detalhado'

export const DEFAULT_PLAN_TAB: PlanTab = 'pedir'
export const PLAN_TAB_BY_ACTION: Record<Exclude<TaskCardAction, 'iniciar' | 'revisar'>, PlanTab> = {
  triar: 'pedir',
  vincular: 'vincular',
}
export const DEFAULT_DEPTH: PlanDepth = 'completo'
export const DEFAULT_DETAIL_LEVEL: PlanDetailLevel = 'medio'
export const PLAN_STEPS = [
  t('backlog.plan.step1'),
  t('backlog.plan.step2'),
  t('backlog.plan.step3'),
  t('backlog.plan.step4'),
] as const
const PLAN_STARTED_TITLE = t('backlog.plan.startedTitle')
export const NO_PLAN_TEXT = t('backlog.plan.noPlanText')

export const REVIEWED_PLAN_META = 'proposta aceita'
const PLAN_LINE_PROPOSED = t('backlog.plan.lineProposed')
export const PLAN_LINE_GENERATING = t('backlog.plan.lineGenerating')
const NO_REPLY_ERROR = t('backlog.plan.noReplyError')
const NO_PROJECT_ERROR = t('backlog.plan.noProjectError')

export interface LinkedPlan {
  id: string
  name: string
  meta: string
}

export interface ItemPlan {
  state: BacklogState
  proposal?: string
  plan?: LinkedPlan
  agent?: Agent
  error?: string
  cancelled?: boolean
  interim?: string
}

const EMPTY_PLAN: ItemPlan = { state: 'vazio' }

function toItemPlan(entry: ItemPlanEntry): ItemPlan {
  return { state: entry.state, proposal: entry.proposal, plan: entry.plan, agent: entry.agent }
}

function linkedPlansOf(entries: ItemPlanEntry[]): LinkedPlan[] {
  const byId = new Map<string, LinkedPlan>()
  entries.forEach((entry) => {
    if (entry.plan) byId.set(entry.plan.id, entry.plan)
  })
  return [...byId.values()]
}

export const useItemPlan = defineStore('itemPlan', () => {
  const states = ref<Record<string, ItemPlan>>({})
  const plans = ref<LinkedPlan[]>([])
  const dialogItemId = ref<string | null>(null)
  const dialogTab = ref<PlanTab>(DEFAULT_PLAN_TAB)
  const feed = useFeed()
  const backlog = useBacklog()
  const triage = useTriage()
  const projects = useProjects()
  const decisions = useDecisions()
  const balloons = useBalloons()
  const requests = useRequests()

  function planOf(itemId: string): ItemPlan {
    return states.value[itemId] ?? EMPTY_PLAN
  }

  function stateOf(itemId: string): BacklogState {
    return planOf(itemId).state
  }

  function stateFor(item: BacklogItem): BacklogState {
    return states.value[item.id]?.state ?? item.state
  }

  function lineFor(item: BacklogItem): string | undefined {
    const state = stateFor(item)
    const saved = states.value[item.id]
    if (state === 'vazio') return undefined
    if (state === 'vinculado' && saved?.plan) return linkedPlanLine(item.title, saved.plan)
    if (state === 'proposto' && saved?.agent) return [agentName(saved.agent), PLAN_LINE_PROPOSED].join(PLAN_LINE_SEPARATOR)
    if (state === 'gerando' && saved?.agent) {
      const open = item.questions?.filter((question) => question.id.startsWith(DECISION_QUESTION_PREFIX) && question.selected === undefined).length ?? 0
      const text = open > 0 ? i18n.global.t('backlog.plan.questionsForYou', { count: open }, open) : PLAN_LINE_GENERATING
      return [agentName(saved.agent), text].join(PLAN_LINE_SEPARATOR)
    }
    return item.plan
  }

  // Pedir e Vincular são modais distintos: o modo vale enquanto o diálogo estiver aberto.
  function openDialog(itemId: string, tab: PlanTab): void {
    dialogTab.value = tab
    dialogItemId.value = itemId
  }

  function closeDialog(): void {
    dialogItemId.value = null
    dialogTab.value = DEFAULT_PLAN_TAB
  }

  function persist(itemId: string): void {
    const current = states.value[itemId]
    const input: ItemPlanInput =
      current?.state === 'proposto' || current?.state === 'vinculado'
        ? { state: current.state, proposal: current.proposal, plan: current.plan, agent: current.agent }
        : { state: EMPTY_PLAN_STATE }
    backlog.savePlan(itemId, input)
  }

  function clearPlan(itemId: string): void {
    reset(itemId)
    persist(itemId)
  }

  function reset(itemId: string): void {
    delete states.value[itemId]
  }

  // Item cancelado continua esperando a resposta do agente, que é descartada ao chegar.
  function isAwaiting(current: ItemPlan | undefined, agent?: Agent): boolean {
    return (
      current?.agent !== undefined &&
      (agent === undefined || current.agent === agent) &&
      (current.state === 'gerando' || current.cancelled === true)
    )
  }

  // Em ordem de pedido: com dois itens esperando o mesmo agente, a resposta é do mais antigo.
  function oldestAwaiting(agent?: Agent): string | undefined {
    return Object.keys(states.value).find((id) => isAwaiting(states.value[id], agent))
  }

  function hasPendingQuestion(itemId: string): boolean {
    return decisions.pending.some((decision) => decision.itemId === itemId && decision.projectId === projects.selected?.id)
  }

  function promoteInterim(itemId: string): void {
    const current = states.value[itemId]
    if (current?.state !== 'gerando' || current.agent === undefined) return
    if (current.interim === undefined) {
      states.value[itemId] = { state: 'vazio', error: NO_REPLY_ERROR }
      return
    }
    states.value[itemId] = { state: 'proposto', agent: current.agent, proposal: current.interim }
    persist(itemId)
  }

  // Recado do agente não é plano: sem etapas no texto, vale o que ele gravou pela ferramenta; sem nenhum, o pedido falhou.
  async function settlePlan(itemId: string, projectId: number): Promise<void> {
    const interim = states.value[itemId]?.interim
    if (interim !== undefined && parseProposal(interim).lots.length > 0) {
      promoteInterim(itemId)
      return
    }
    await backlog.reloadAfterAgentChange(projectId)
    if (states.value[itemId]?.state !== 'gerando') return
    const saved = backlog.planEntries.find((entry) => entry.itemId === itemId)
    states.value[itemId] = saved ? toItemPlan(saved) : { state: 'vazio', error: NO_REPLY_ERROR }
  }

  function selectedProjectId(): number {
    const projectId = projects.selected?.id
    if (projectId === undefined) throw new Error(NO_PROJECT_ERROR)
    return projectId
  }

  async function dispatch(
    item: BacklogItem,
    agent: Agent,
    prompt: string,
    onDone?: (result: RunResult) => void,
  ): Promise<boolean> {
    const projectId = selectedProjectId()
    const itemId = item.id
    states.value[itemId] = { state: 'gerando', agent }
    const tracked = states.value[itemId]
    const accepted = await requests.send(prompt, agent, {
      projectId,
      itemId,
      onSettled: async (result: RunResult) => {
        // Deixa o watcher do feed processar a resposta antes de decidir pelo atalho.
        await nextTick()
        try {
          if (states.value[itemId] !== tracked) return
          if (tracked.cancelled || result === 'cancelled' || result === 'paused' || result === 'failed') {
            reset(itemId)
            return
          }
          if (result === 'finished' && !hasPendingQuestion(itemId)) await settlePlan(itemId, projectId)
        } finally {
          onDone?.(result)
        }
      },
    })
    if (!accepted && states.value[itemId] === tracked) reset(itemId)
    return accepted
  }

  // O líder só escolhe o responsável depois do plano pronto: em paralelo os dois gravavam planos diferentes no mesmo card.
  function assignAfterPlan(itemId: string): void {
    const item = backlog.items.find((current) => current.id === itemId)
    const hasPlan = states.value[itemId]?.state === 'proposto' || states.value[itemId]?.state === 'vinculado'
    if (item && hasPlan) void triage.requestTriage(item, { planned: true })
  }

  async function request(
    itemId: string,
    agent: Agent,
    depth: PlanDepth,
    note = '',
    detailLevel: PlanDetailLevel = DEFAULT_DETAIL_LEVEL,
    executionStyle?: TaskExecutionStyle | null,
  ): Promise<boolean> {
    const item = backlog.items.find((current) => current.id === itemId)
    if (!item) return false
    backlog.setPlanNote(itemId, note)
    if (executionStyle !== undefined && executionStyle !== (item.executionStyle ?? null)) {
      await backlog.setItemExecutionStyle(itemId, executionStyle)
    }
    const accepted = await dispatch(item, agent, buildPlanPrompt(item, depth, detailLevel, executionStyle), () => assignAfterPlan(itemId))
    if (accepted) {
      balloons.alert(PLAN_STARTED_TITLE, t('backlog.plan.startedBody', { agent: agentName(agent), title: item.title }))
    }
    return accepted
  }

  async function requestAndWait(
    itemId: string,
    agent: Agent = DEFAULT_RECIPIENT,
    depth: PlanDepth = DEFAULT_DEPTH,
    note = '',
    detailLevel: PlanDetailLevel = DEFAULT_DETAIL_LEVEL,
  ): Promise<RunResult | 'rejected'> {
    const item = backlog.items.find((current) => current.id === itemId)
    if (!item) return 'rejected'
    if (note !== '') backlog.setPlanNote(itemId, note)
    return new Promise<RunResult | 'rejected'>((resolve) => {
      dispatch(item, agent, buildPlanPrompt(item, depth, detailLevel), (result) => {
        assignAfterPlan(itemId)
        resolve(result)
      })
        .then((accepted) => {
          if (!accepted) resolve('rejected')
        })
        .catch(() => resolve('rejected'))
    })
  }

  async function adjust(itemId: string, instruction: string): Promise<void> {
    const item = backlog.items.find((current) => current.id === itemId)
    const current = states.value[itemId]
    const text = instruction.trim()
    if (!item || current?.state !== 'proposto' || !current.agent || !current.proposal || text === '') return
    await dispatch(item, current.agent, buildAdjustPrompt(item, current.proposal, text))
  }

  // O card nasce antes da resposta para o fluxo de geração acompanhar o estado; retryItemId reaproveita o card de uma triagem que falhou.
  async function importFree(title: string, text: string, agent: Agent, retryItemId?: string): Promise<string | undefined> {
    const projectId = selectedProjectId()
    let item = retryItemId === undefined ? undefined : backlog.items.find((current) => current.id === retryItemId)
    if (!item) {
      const created = await createBacklogItem(projectId, { title, origin: ORIGIN_USER, links: [] })
      await backlog.reloadAfterAgentChange(projectId)
      item = backlog.items.find((current) => current.id === created.id) ?? created
    }
    void dispatch(item, agent, buildImportPrompt(title, text))
    return item.id
  }

  async function importExact(title: string, protocol: string): Promise<BacklogItem> {
    const projectId = selectedProjectId()
    const item = await importPlan(projectId, title, protocol)
    await backlog.reloadAfterAgentChange(projectId)
    return item
  }

  async function edit(itemId: string, proposal: string, expectedUpdatedAt?: number): Promise<PlanArtifactDetail> {
    const artifact = await updateItemPlan(selectedProjectId(), itemId, proposal, expectedUpdatedAt)
    const current = states.value[itemId]
    if (current) current.proposal = proposal
    return artifact
  }

  function cancel(itemId: string): void {
    const current = states.value[itemId]
    if (!current || (current.state !== 'gerando' && current.state !== 'triagem')) return
    // Muda no lugar: request() compara a identidade do registro para limpar o cancelado quando o envio termina.
    current.state = 'vazio'
    current.cancelled = true
  }

  function discard(itemId: string): void {
    clearPlan(itemId)
  }

  function promoteToReady(itemId: string): void {
    if (backlog.items.find((current) => current.id === itemId)?.column === DEFAULT_COLUMN) backlog.moveTo(itemId, READY_COLUMN)
  }

  function accept(itemId: string): void {
    const item = backlog.items.find((current) => current.id === itemId)
    const current = states.value[itemId]
    const canAccept =
      current?.state === 'proposto' ||
      (current?.state === 'triagem' && Boolean(current.proposal?.trim()))
    if (!item || !canAccept) return
    const plan: LinkedPlan = { id: itemId, name: item.title, meta: REVIEWED_PLAN_META }
    plans.value = [...plans.value.filter((entry) => entry.id !== plan.id), plan]
    states.value[itemId] = {
      state: 'vinculado',
      plan,
      proposal: current.proposal,
      agent: current.agent,
    }
    item.state = 'vinculado'
    persist(itemId)
    backlog.addTags(itemId, parseProposal(current.proposal ?? '').tags)
    promoteToReady(itemId)
  }

  function link(itemId: string, planId: string): void {
    const plan = plans.value.find((current) => current.id === planId)
    if (!plan) return
    states.value[itemId] = { state: 'vinculado', plan, agent: states.value[planId]?.agent }
    persist(itemId)
    const item = backlog.items.find((current) => current.id === itemId)
    if (item) void triage.requestTriage(item, { planned: true })
    if (plan.meta === REVIEWED_PLAN_META) promoteToReady(itemId)
  }

  function unlink(itemId: string): void {
    const column = backlog.items.find((current) => current.id === itemId)?.column
    clearPlan(itemId)
    if (column === READY_COLUMN) backlog.moveTo(itemId, DEFAULT_COLUMN)
  }

  function isReviewed(itemId: string): boolean {
    return states.value[itemId]?.state === 'vinculado' && states.value[itemId]?.plan?.meta === REVIEWED_PLAN_META
  }

  function receive(entry: (typeof feed.feed)[number]): void {
    if (entry.type === 'error') {
      const id = oldestAwaiting()
      if (id !== undefined) states.value[id] = states.value[id]?.cancelled ? { state: 'vazio' } : { state: 'vazio', error: entry.message }
      return
    }
    if (entry.type !== 'message') return
    if (entry.to !== 'user' || entry.from === 'user') return
    const id = oldestAwaiting(entry.from)
    if (id === undefined) return
    if (states.value[id]?.cancelled) {
      states.value[id] = { state: 'vazio' }
      return
    }
    if (isFinalReply(entry.text)) {
      states.value[id] = { state: 'proposto', agent: entry.from, proposal: entry.text }
      persist(id)
      return
    }
    const current = states.value[id]
    if (current) current.interim = entry.text
  }

  watch(
    () => feed.feed.length,
    (length, previous) => {
      if (length > previous) feed.feed.slice(previous).forEach(receive)
    },
  )

  watch(
    () => backlog.planEntries,
    (entries) => {
      const awaiting = Object.entries(states.value).filter(
        ([itemId, current]) =>
          (current.state === 'gerando' || current.cancelled === true) &&
          backlog.items.some((item) => item.id === itemId),
      )
      states.value = {
        ...Object.fromEntries(entries.map((entry) => [entry.itemId, toItemPlan(entry)])),
        ...Object.fromEntries(awaiting),
      }
      plans.value = linkedPlansOf(entries)
    },
    { immediate: true },
  )

  function proposalFor(item: BacklogItem): ParsedProposal | undefined {
    const proposal = states.value[item.id]?.proposal
    return proposal ? parseProposal(proposal) : undefined
  }

  return {
    states,
    plans,
    dialogItemId,
    dialogTab,
    planOf,
    stateOf,
    stateFor,
    lineFor,
    proposalFor,
    openDialog,
    closeDialog,
    isReviewed,
    request,
    requestAndWait,
    hasPendingQuestion,
    promoteInterim,
    adjust,
    importFree,
    importExact,
    edit,
    cancel,
    accept,
    discard,
    link,
    unlink,
  }
})
