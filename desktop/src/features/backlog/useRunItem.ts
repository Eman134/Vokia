import { ref, watch } from 'vue'
import { defineStore } from 'pinia'
import type { Agent } from '../team/events'
import { agentName, DEFAULT_RECIPIENT } from '../team/agents'
import { useRequests, type RunResult } from '../team/useRequests'
import { useDecisions } from '../decisions/useDecisions'
import { useFeed } from '../team/useFeed'
import { useProjects } from '../projects/useProjects'
import type { BacklogItem } from './backlogTypes'
import { stopTaskRun } from './backlogApi'
import { useBacklog, type RunColumn } from './useBacklog'
import { useItemPlan } from './useItemPlan'
import { isRunnableColumn } from './runnableColumn'

const RUN_TITLE_PREFIX = 'Execute o item'
const DESCRIPTION_HEADING = 'Descrição'
const CRITERIA_HEADING = 'Critérios'
const PLAN_HEADING = 'Plano'
const THREAD_NOTE = (itemId: string) =>
  `Card: ${itemId}. Responda e avise nesta thread, sempre citando o id do card.`
const RUN_CLOSING = 'Avise Ember ao começar e ao terminar.'
const SENT_PREFIX = 'Execução enviada para '
const QUEUED_SUFFIX = ' está ocupado; o pedido espera na fila dele.'
const SENT_NOTE = (agent: string) => `${SENT_PREFIX}${agent}.`
const QUEUED_NOTE = (agent: string) => `${agent}${QUEUED_SUFFIX}`
const DONE_NOTE = (agent: string) => `Execução concluída por ${agent}.`
const NOT_SENT_NOTE = 'A execução não foi enviada.'
const FAILED_NOTE = 'A execução falhou; veja o erro na barra.'
const CANCELLED_NOTE = 'Execução cancelada na fila.'
const STOPPED_NOTE = 'Execução interrompida pelo usuário.'
const PAUSED_NOTE = 'Execução pausada pelo limite de uso; retome pelo aviso da barra.'
const INTERRUPTED_NOTE = 'Execução interrompida: o app foi fechado ou o projeto trocado antes do fim.'
const MOVED_NOTE = (label: string) => `Execução terminou (${label}) com o card já movido.`
const RESULT_LABEL: Record<RunResult, string> = {
  finished: 'concluída',
  failed: 'falhou',
  paused: 'pausada',
  cancelled: 'cancelada',
}
// Com o card nessas colunas há execução (ou resto dela): Rodar não envia outro pedido.

interface Settlement {
  result: RunResult
  agent: Agent
}

interface AwayRun {
  projectId: number
  itemId: string
  settlement: Settlement
}

export function buildRunPrompt(item: BacklogItem, planText: string): string {
  const sections = [`${RUN_TITLE_PREFIX} "${item.title}".`, THREAD_NOTE(item.id)]
  if (item.description) sections.push(`${DESCRIPTION_HEADING}: ${item.description}`)
  const criteria = item.criteria ?? []
  if (criteria.length > 0) {
    const hasCompleted = criteria.some((criterion) => criterion.done)
    const list = criteria
      .map((criterion) => `- [${criterion.done ? 'x' : ' '}] ${criterion.id}: ${criterion.text}`)
      .join('\n')
    sections.push(`${CRITERIA_HEADING}:\n${list}`)
    if (hasCompleted || (item.activity?.length ?? 0) > 0) {
      sections.push(
        'Retomada e verificação de etapas: confira o estado real no worktree/repositório e nos critérios acima; valide o que já foi implementado (incluindo etapas pendentes já adiantadas), marque os critérios verificados e prossiga apenas com o restante até concluir e enviar para revisão.',
      )
    }
  }
  if (planText) sections.push(`${PLAN_HEADING}:\n${planText}`)
  sections.push(RUN_CLOSING)
  return sections.join('\n\n')
}

const RUN_HEADER = new RegExp(`^${RUN_TITLE_PREFIX} "(.*)"\\.$`)

export function runTitleOf(text: string): string | undefined {
  return RUN_HEADER.exec(text.split('\n', 1)[0] ?? '')?.[1]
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

function outcomeOf(result: RunResult, agent: Agent): { column: RunColumn; note: string } {
  switch (result) {
    case 'finished':
      return { column: 'In review', note: DONE_NOTE(agentName(agent)) }
    case 'failed':
      return { column: 'Ready', note: FAILED_NOTE }
    case 'paused':
      return { column: 'Ready', note: PAUSED_NOTE }
    case 'cancelled':
      return { column: 'Ready', note: CANCELLED_NOTE }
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

  function findItem(itemId: string): BacklogItem | undefined {
    return backlog.items.find((current) => current.id === itemId)
  }

  function isLoaded(projectId: number): boolean {
    return backlog.loadedProjectId === projectId
  }

  function isRunning(itemId: string): boolean {
    const projectId = backlog.loadedProjectId
    return projectId !== null && running.value[runKey(projectId, itemId)] === true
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

  function applySettlement(itemId: string, { result, agent }: Settlement): void {
    const item = findItem(itemId)
    if (item === undefined) return
    if (item.column !== 'In progress') {
      backlog.addActivity(itemId, MOVED_NOTE(RESULT_LABEL[result]))
      return
    }
    const { column, note } = outcomeOf(result, agent)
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
    if (isLoaded(projectId)) backlog.addActivity(itemId, QUEUED_NOTE(agentName(agent)))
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
        backlog.setRunColumn(item.id, 'Ready', INTERRUPTED_NOTE)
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
    options?: { ignorePendingDecision?: boolean },
  ): Promise<void> {
    const item = findItem(itemId)
    const projectId = backlog.loadedProjectId
    if (item === undefined || projectId === null || !canRun(itemId)) return
    if (!options?.ignorePendingDecision && hasPendingDecision(itemId)) {
      feed.notify('Há uma pergunta ou decisão pendente neste card. Responda antes de iniciar ou confirme para seguir.')
      return
    }
    if (itemPlan.stateFor(item) === 'proposto') {
      itemPlan.accept(itemId)
    }
    const agent = delegateTo ?? itemPlan.planOf(itemId).agent ?? DEFAULT_RECIPIENT
    running.value[runKey(projectId, itemId)] = true
    backlog.setRunColumn(itemId, 'In progress', SENT_NOTE(agentName(agent)))
    const accepted = await requests.send(buildRunPrompt(item, planTextOf(itemId)), agent, {
      projectId,
      itemId,
      onQueued: () => noteQueued(projectId, itemId, agent),
      onSettled: (result) => settle(projectId, itemId, { result, agent }),
    })
    if (!accepted) {
      delete running.value[runKey(projectId, itemId)]
      if (isLoaded(projectId)) backlog.setRunColumn(itemId, 'Ready', NOT_SENT_NOTE)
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
      backlog.addActivity(itemId, `Não foi possível interromper no agente: ${error instanceof Error ? error.message : String(error)}`)
    }
    const current = findItem(itemId)
    if (!cancelledInQueue && current?.column === 'In progress') {
      backlog.setRunColumn(itemId, 'Ready', STOPPED_NOTE)
    }
  }

  return { canRun, isRunning, hasPendingDecision, run, stop }
})
