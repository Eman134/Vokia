import { ref, watch } from 'vue'
import { defineStore } from 'pinia'
import type { Agent } from '../team/events'
import { agentName, DEFAULT_RECIPIENT } from '../team/agents'
import { useRequests, type RunResult } from '../team/useRequests'
import { useDecisions } from '../decisions/useDecisions'
import { useFeed } from '../team/useFeed'
import { useProjects } from '../projects/useProjects'
import { isUnassigned, type BacklogItem, type TaskExecutionStyle } from './backlogTypes'
import { stopTaskRun } from './backlogApi'
import { i18n } from '../../i18n'
import { useBacklog, type RunColumn } from './useBacklog'
import { useItemPlan } from './useItemPlan'
import { isRunnableColumn } from './runnableColumn'
import { parseProposal, planForExecution, userRequestParagraphs } from './planProposal'
import { isStageDone, stagesOf } from '../artifacts/planProgress'
import type { OrchestrationSnapshot } from '../orchestration/orchestrationTypes'
import { useOrchestration } from '../orchestration/useOrchestration'
import { RUN_TITLE_PREFIX } from './runPrompt'

const SENT_PREFIX = 'Execução enviada para '
const QUEUED_SUFFIX = ' está ocupado; o pedido espera na fila dele.'
// Com o card nessas colunas há execução (ou resto dela): Rodar não envia outro pedido.

function tr(key: string, params?: Record<string, unknown>): string {
  return params ? i18n.global.t(key, params) : i18n.global.t(key)
}

interface Settlement {
  result: RunResult
  agent: Agent
}

interface AwayRun {
  projectId: number
  itemId: string
  settlement: Settlement
}

export interface BuildRunPromptOptions {
  executionStyle?: TaskExecutionStyle | null
  agentIsLeader?: boolean
  executorName?: string
}

const SOLO_RUN_INSTRUCTION =
  'Modo de execução: Ponta a ponta (agente solo). Você é o único responsável por implementar, testar e concluir esta task de ponta a ponta — NÃO delegue etapas de implementação para outros agentes. Se quiser uma segunda opinião, discussão rápida ou revisão pontual de colegas, consulte-os explicitamente como observadores/revisores (via delegate com kind="revisar" ou kind="pesquisar", pedindo apenas parecer objetivo sem editar arquivos).'
const TEAM_RUN_INSTRUCTION =
  'Modo de execução: Time. Orquestre e delegue as etapas aos agentes do time conforme o plano e o mapa de orquestração.'
const LEADER_DECISION_INSTRUCTION =
  'Modo de execução ainda não definido pelo usuário. Como você é líder de um time, se houver dúvida entre orquestrar com o time ou executar de ponta a ponta sozinho (com os demais agentes atuando apenas como observadores/revisores para opiniões e revisão), abra uma decisão via request_decision (kind: "escolha", title: "Como deseja executar esta task?", options: ["Seguir com o time", "Executar de ponta a ponta (outros só observam/revisam)"]) antes de iniciar. Ao receber a resposta, registre a escolha no card via update_card (execution_style: "team" ou "solo") e siga no modo escolhido.'

export function buildRunPrompt(
  item: BacklogItem,
  planText: string,
  options: BuildRunPromptOptions = {},
): string {
  const sections = [
    `${RUN_TITLE_PREFIX} "${item.title}".`,
    tr('runItem.threadNote', { itemId: item.id }),
    ...userRequestParagraphs(item),
  ]
  if (item.description) sections.push(`${tr('runItem.descriptionHeading')}: ${item.description}`)
  const effectiveStyle = options.executionStyle !== undefined ? options.executionStyle : (item.executionStyle ?? null)
  if (effectiveStyle === 'solo') {
    sections.push(SOLO_RUN_INSTRUCTION)
  } else if (effectiveStyle === 'team') {
    sections.push(TEAM_RUN_INSTRUCTION)
  } else if (options.agentIsLeader) {
    sections.push(LEADER_DECISION_INSTRUCTION)
  }
  const criteria = item.criteria ?? []
  if (criteria.length > 0) {
    const hasCompleted = criteria.some((criterion) => criterion.done)
    const list = criteria
      .map((criterion) => `- [${criterion.done ? 'x' : ' '}] ${criterion.id}: ${criterion.text}`)
      .join('\n')
    sections.push(`${tr('runItem.criteriaHeading')}:\n${list}`)
    if (hasCompleted || (item.activity?.length ?? 0) > 0) {
      sections.push(tr('runItem.resumeVerificationNote'))
    }
  }
  if (planText) sections.push(`${tr('runItem.planHeading')}:\n${planForExecution(planText)}`)
  sections.push(tr('runItem.runClosing'))
  return sections.join('\n\n')
}

// Só o app escreve estas notas ao rodar um card; o que o agente move com #card tem outra atividade por último.
function isOwnRun(item: BacklogItem): boolean {
  const last = item.activity?.at(-1)?.text
  return last !== undefined && (last.startsWith(SENT_PREFIX) || last.endsWith(QUEUED_SUFFIX))
}

// Ids de item se repetem entre projetos: a chave de execução inclui o projeto.
function runKey(projectId: number, itemId: string): string {
  return `${projectId}:${itemId}`
}

function teamLeaderOf(snapshot: OrchestrationSnapshot | null, agent: Agent | undefined): Agent | undefined {
  if (!snapshot || !agent) return undefined
  for (const placement of snapshot.placements) {
    if (placement.agentId !== agent) continue
    const leader = snapshot.teams.find((team) => team.id === placement.teamId)?.leaderAgent?.trim()
    if (leader) return leader
  }
  return undefined
}

export function isTeamLeader(snapshot: OrchestrationSnapshot | null, agent: Agent | undefined): boolean {
  if (!snapshot || !agent) return false
  const leadsTeamWithPeers = snapshot.teams.some(
    (team) =>
      team.leaderAgent === agent &&
      snapshot.placements.some((placement) => placement.teamId === team.id && placement.agentId !== agent),
  )
  if (leadsTeamWithPeers) return true
  return (
    snapshot.settings.leaderAgent?.trim() === agent &&
    snapshot.placements.some((placement) => placement.agentId !== agent)
  )
}

export function resolveExecutionAgent(
  item: BacklogItem,
  delegateTo: Agent | undefined,
  snapshot: OrchestrationSnapshot | null,
  planAgent?: Agent,
  executionStyleOverride?: TaskExecutionStyle | null,
): Agent {
  if (delegateTo) return delegateTo
  const style = executionStyleOverride !== undefined ? executionStyleOverride : (item.executionStyle ?? null)
  if (!isUnassigned(item)) {
    if (style === 'team') return teamLeaderOf(snapshot, item.who) ?? item.who
    return item.who
  }
  const planTeamLeader = teamLeaderOf(snapshot, planAgent)
  if (planTeamLeader) return planTeamLeader
  const defaultLeader = snapshot?.settings.leaderAgent?.trim()
  if (defaultLeader) return defaultLeader
  if (planAgent) return planAgent
  return DEFAULT_RECIPIENT
}

function outcomeOf(result: RunResult, agent: Agent, hasPendingWork = false): { column: RunColumn; note: string } {
  switch (result) {
    case 'finished':
      if (hasPendingWork) {
        return { column: 'In progress', note: tr('runItem.dispatchedNote', { agent: agentName(agent) }) }
      }
      return { column: 'In review', note: tr('runItem.doneNote', { agent: agentName(agent) }) }
    case 'failed':
      return { column: 'Ready', note: tr('runItem.failedNote') }
    case 'paused':
      return { column: 'Ready', note: tr('runItem.pausedNote') }
    case 'cancelled':
      return { column: 'Ready', note: tr('runItem.cancelledNote') }
  }
}

export const useRunItem = defineStore('runItem', () => {
  const running = ref<Record<string, true>>({})
  // Término de execução de projeto que não está carregado: aplicado quando ele voltar a carregar.
  const awayRuns = new Map<string, AwayRun>()
  const backlog = useBacklog()
  const itemPlan = useItemPlan()
  const requests = useRequests()
  const decisions = useDecisions()
  const feed = useFeed()
  const projects = useProjects()
  const orchestration = useOrchestration()

  function findItem(itemId: string): BacklogItem | undefined {
    return backlog.items.find((current) => current.id === itemId)
  }

  function isLoaded(projectId: number): boolean {
    return backlog.loadedProjectId === projectId
  }

  function isRunning(itemId: string): boolean {
    const projectId = backlog.loadedProjectId
    if (projectId === null) return false
    if (running.value[runKey(projectId, itemId)] === true) return true
    const item = findItem(itemId)
    if (item?.column === 'In progress') return true
    const stages = stagesOf(backlog.items, itemId)
    const trackedIds = new Set([itemId, ...stages.map((stage) => stage.id)])
    if (feed.activeAgentsForItems(trackedIds).size > 0) return true
    if (
      orchestration.snapshot?.taskStages.some(
        (stage) => stage.projectId === projectId && trackedIds.has(stage.itemId) && stage.state === 'em_andamento',
      )
    ) {
      return true
    }
    return false
  }

  function canRun(itemId: string): boolean {
    const item = findItem(itemId)
    const projectId = backlog.loadedProjectId
    return (
      item !== undefined &&
      !item.error &&
      projectId !== null &&
      projectId === projects.selected?.id &&
      isRunnableColumn(item.column) &&
      !isRunning(itemId)
    )
  }

  // Sem o texto do plano próprio (plano vinculado de outro item), vale o do plano de origem.
  function planTextOf(itemId: string): string {
    const current = itemPlan.planOf(itemId)
    if (current.proposal) return current.proposal
    const origin = current.plan ? itemPlan.planOf(current.plan.id).proposal : undefined
    return origin || (current.plan?.name ?? '')
  }

  // Turno inicial do orquestrador/líder pode encerrar enquanto etapas do plano ou delegações continuam pendentes.
  function hasPendingExecution(item: BacklogItem, executionAgent?: Agent): boolean {
    if (item.criteria?.some((criterion) => !criterion.done)) return true
    if (hasPendingDecision(item.id)) return true
    const stages = stagesOf(backlog.items, item.id)
    if (stages.some((stage) => !isStageDone(stage))) return true
    if (item.children !== undefined && item.children.total > 0 && item.children.done < item.children.total) {
      return true
    }
    if (stages.length === 0 && parseProposal(planTextOf(item.id)).lots.length > 0) return true
    const trackedIds = new Set([item.id, ...stages.map((stage) => stage.id)])
    if (feed.activeAgentsForItems(trackedIds).size > 0) return true
    const projectId = backlog.loadedProjectId
    if (projectId !== null) {
      if (
        orchestration.snapshot?.taskStages.some(
          (stage) => stage.projectId === projectId && trackedIds.has(stage.itemId) && stage.state !== 'concluida',
        )
      ) {
        return true
      }
      for (const batch of orchestration.batches.values()) {
        if (batch.projectId !== projectId || batch.done) continue
        const matchesBatch = batch.itemId
          ? trackedIds.has(batch.itemId)
          : executionAgent === undefined || batch.leader === executionAgent
        if (matchesBatch) return true
      }
    }
    return false
  }

  function applySettlement(itemId: string, { result, agent }: Settlement): void {
    const item = findItem(itemId)
    if (item === undefined) return
    if (item.column !== 'In progress') {
      backlog.addActivity(itemId, tr('runItem.movedNote', { label: tr(`runItem.result.${result}`) }))
      return
    }
    const { column, note } = outcomeOf(result, agent, result === 'finished' && hasPendingExecution(item, agent))
    if (column === item.column) {
      backlog.addActivity(itemId, note)
      return
    }
    backlog.setRunColumn(itemId, column, note)
  }

  function settle(projectId: number, itemId: string, settlement: Settlement): void {
    delete running.value[runKey(projectId, itemId)]
    if (isLoaded(projectId)) {
      applySettlement(itemId, settlement)
      return
    }
    awayRuns.set(runKey(projectId, itemId), { projectId, itemId, settlement })
  }

  function noteQueued(projectId: number, itemId: string, agent: Agent): void {
    if (isLoaded(projectId)) {
      backlog.addActivity(itemId, `${agentName(agent)}${tr('runItem.queuedSuffix')}`)
    }
  }

  // Execução do app que ficou In progress sem resultado em memória (app fechado ou projeto trocado) volta a Ready;
  // card que o agente moveu continua onde está.
  function reconcile(projectId: number): void {
    for (const [key, away] of awayRuns) {
      if (away.projectId !== projectId) continue
      awayRuns.delete(key)
      applySettlement(away.itemId, away.settlement)
    }
    for (const item of backlog.items) {
      if (item.column === 'In progress' && running.value[runKey(projectId, item.id)] !== true && isOwnRun(item)) {
        backlog.setRunColumn(item.id, 'Ready', tr('runItem.interruptedNote'))
      }
    }
  }

  watch(
    () => backlog.loadedProjectId,
    (projectId) => {
      if (projectId !== null) reconcile(projectId)
    },
  )

  function hasPendingDecision(itemId: string): boolean {
    const item = findItem(itemId)
    const hasOpenQuestion = item?.questions?.some((question) => question.selected === undefined) ?? false
    const hasPending = decisions.pending.some((decision) => decision.itemId === itemId)
    return hasOpenQuestion || hasPending
  }

  async function run(
    itemId: string,
    delegateTo?: Agent,
    options?: { ignorePendingDecision?: boolean; executionStyle?: TaskExecutionStyle | null },
  ): Promise<void> {
    const item = findItem(itemId)
    const projectId = backlog.loadedProjectId
    if (item === undefined || projectId === null || !canRun(itemId)) return
    if (!options?.ignorePendingDecision && hasPendingDecision(itemId)) {
      feed.notify(tr('runItem.pendingDecision'))
      return
    }
    const planState = itemPlan.stateFor(item)
    const currentPlan = itemPlan.planOf(itemId)
    if (planState === 'proposto' || (planState === 'triagem' && Boolean(currentPlan.proposal?.trim()))) {
      itemPlan.accept(itemId)
    }
    if (itemPlan.stateFor(item) === 'vinculado' && item.state === 'triagem') {
      item.state = 'vinculado'
    }
    const effectiveStyle =
      options?.executionStyle !== undefined ? options.executionStyle : (item.executionStyle ?? null)
    const agent = resolveExecutionAgent(
      item,
      delegateTo,
      orchestration.snapshot,
      itemPlan.planOf(itemId).agent,
      effectiveStyle,
    )
    const agentIsLeader = isTeamLeader(orchestration.snapshot, agent)
    running.value[runKey(projectId, itemId)] = true
    backlog.setRunColumn(itemId, 'In progress', tr('runItem.sentNote', { agent: agentName(agent) }))
    const accepted = await requests.send(
      buildRunPrompt(item, planTextOf(itemId), {
        executionStyle: effectiveStyle,
        agentIsLeader,
        executorName: agentName(agent),
      }),
      agent,
      {
        projectId,
        itemId,
        onQueued: () => noteQueued(projectId, itemId, agent),
        onSettled: (result) => settle(projectId, itemId, { result, agent }),
      },
    )
    if (!accepted) {
      delete running.value[runKey(projectId, itemId)]
      if (isLoaded(projectId)) backlog.setRunColumn(itemId, 'Ready', tr('runItem.notSentNote'))
    }
  }

  async function stop(itemId: string): Promise<void> {
    const projectId = backlog.loadedProjectId
    if (projectId === null) return
    const cancelledInQueue = requests.cancelForItem(projectId, itemId)
    delete running.value[runKey(projectId, itemId)]
    try {
      await stopTaskRun(projectId, itemId)
    } catch (error) {
      backlog.addActivity(
        itemId,
        tr('runItem.stopFailed', { error: error instanceof Error ? error.message : String(error) }),
      )
    }
    const current = findItem(itemId)
    if (!cancelledInQueue && current?.column === 'In progress') {
      backlog.setRunColumn(itemId, 'Ready', tr('runItem.stoppedNote'))
    }
  }

  return { canRun, isRunning, hasPendingDecision, run, stop }
})
