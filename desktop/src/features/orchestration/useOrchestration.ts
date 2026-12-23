import { ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useProjects } from '../projects/useProjects'
import { onEvent } from '../team/eventRegistry'
import { useFeed } from '../team/useFeed'
import type { Agent, VokiaBatchProgress } from '../team/events'
import { syncFlowDrafts } from './flowSync'
import * as orchestrationApi from './orchestrationApi'
import type { FlowProblem, OrchPlacementDraft, OrchTaskStage, OrchTeamDraft, OrchestrationSnapshot, TeamFlowDraft } from './orchestrationTypes'
import { forgetFlowDraft } from './useFlowDraft'

// A orquestração é por projeto: recarregada a cada evento de mudança e ao trocar de projeto selecionado.
function parseProblems(error: unknown): FlowProblem[] {
  try {
    const parsed: unknown = JSON.parse(errorText(error))
    return Array.isArray(parsed) ? (parsed as FlowProblem[]) : []
  } catch {
    return []
  }
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

export function batchKey(batch: Pick<VokiaBatchProgress, 'projectId' | 'leader' | 'itemId'>): string {
  return `${batch.projectId}:${batch.leader}:${batch.itemId ?? ''}`
}

export const useOrchestration = defineStore('orchestration', () => {
  const projects = useProjects()
  const snapshot = ref<OrchestrationSnapshot | null>(null)
  // Placar de cada lote aberto, por projeto, líder e card; o evento done tira o lote da lista.
  const batches = ref(new Map<string, VokiaBatchProgress>())

  function applyBatchProgress(event: VokiaBatchProgress): void {
    const key = batchKey(event)
    const next = new Map(batches.value)
    if (event.done) {
      next.delete(key)
    } else {
      next.set(key, event)
    }
    batches.value = next
  }

  // O evento traz a etapa já gravada; o snapshot só é recarregado nas mudanças de configuração.
  function applyTaskStage(stage: OrchTaskStage): void {
    const current = snapshot.value
    if (current === null) return
    const others = current.taskStages.filter((known) => known.projectId !== stage.projectId || known.itemId !== stage.itemId)
    current.taskStages = [...others, stage]
  }
  const feed = useFeed()
  let loadSeq = 0

  function reportError(error: unknown): void {
    feed.feed.push({ type: 'error', message: errorText(error) })
  }

  // Resposta de carga anterior é descartada pela sequência; ao trocar de projeto, limpa rascunhos do projeto anterior.
  async function load(resetDrafts = false): Promise<boolean> {
    const seq = (loadSeq += 1)
    try {
      const next = await orchestrationApi.fetchOrchestration()
      if (seq !== loadSeq) return false
      const previousTeamIds = snapshot.value?.teams.map((team) => team.id) ?? []
      if (resetDrafts) {
        for (const teamId of previousTeamIds) forgetFlowDraft(teamId)
      }
      snapshot.value = next
      syncFlowDrafts(next, resetDrafts ? [] : previousTeamIds)
      return true
    } catch (error) {
      if (seq === loadSeq) reportError(error)
      return false
    }
  }

  watch(
    () => projects.selected?.id ?? null,
    (nextId, prevId) => {
      if (nextId === prevId) return
      if (nextId === null) {
        for (const team of snapshot.value?.teams ?? []) forgetFlowDraft(team.id)
        snapshot.value = null
        return
      }
      void load(true)
    },
  )

  // Escrita não mexe no estado: a tela muda quando o evento orchestration-changed recarregar.
  async function write(operation: () => Promise<unknown>): Promise<boolean> {
    try {
      await operation()
      return true
    } catch (error) {
      reportError(error)
      return false
    }
  }

  function placeAgent(draft: OrchPlacementDraft): Promise<boolean> {
    return write(() => orchestrationApi.placeAgent(draft))
  }

  function saveTeam(draft: OrchTeamDraft, leaderAgent: Agent | null): Promise<boolean> {
    return write(() => orchestrationApi.saveTeam(draft, leaderAgent))
  }

  function deleteTeam(id: string): Promise<boolean> {
    return write(() => orchestrationApi.deleteTeam(id))
  }

  // Salva a estrutura do fluxo. Recusa do backend volta como a lista de problemas (JSON); outro erro vai ao feed.
  async function saveFlow(teamId: string, flow: TeamFlowDraft): Promise<{ saved: boolean; problems: FlowProblem[] }> {
    try {
      snapshot.value = await orchestrationApi.saveTeamFlow(teamId, flow)
      return { saved: true, problems: [] }
    } catch (error) {
      const problems = parseProblems(error)
      if (problems.length === 0) reportError(error)
      return { saved: false, problems }
    }
  }

  void load()

  return {
    snapshot,
    batches,
    applyBatchProgress,
    applyTaskStage,
    load,
    reload: load,
    saveFlow,
    placeAgent,
    saveTeam,
    deleteTeam,
  }
})

export function registerOrchestrationEvents(): void {
  onEvent('orchestration-changed', () => void useOrchestration().reload())
  onEvent('batch-progress', (event) => useOrchestration().applyBatchProgress(event))
  onEvent('task-stage', (event) => useOrchestration().applyTaskStage(event.stage))
}
