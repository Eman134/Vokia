import type { Agent } from '../../team/events'
import { endLineKey, lineKey, START_LINE_KEY, type FlowEdge, type LineKind } from '../flowGraph'
import { SAME_LEVEL_TOLERANCE } from '../flowValidation'
import { VIEW_COPY } from '../orchestrationLabels'
import type { WhenEvent } from '../orchestrationTypes'
import type { FlowDraft, FlowNodeConfig } from '../useFlowDraft'
import { endNodeOf, type FlowLineEditors } from './useFlowLineEditors'
import type { FlowSelection } from './useFlowSelection'
import { useTransientHint } from './useTransientHint'

// Ações do desenho que mexem no rascunho e depois ajustam a seleção.
export function useFlowEditing(draft: FlowDraft, selection: FlowSelection, lines: FlowLineEditors) {
  const { hint, show: showHint } = useTransientHint()

  // Linha recém-criada já fica selecionada: a barra com síncrona ou assíncrona aparece na hora.
  function link(from: Agent, to: Agent): void {
    draft.link(from, to)
    selection.selectLine(lineKey({ from, to }))
  }

  // Comunicação é só entre agentes da mesma linha (altura parecida); em linhas diferentes a ligação é cancelada com a dica.
  function linkCommunication(from: Agent, to: Agent, fromY: number, toY: number): void {
    const bothAgents = draft.agents.value.includes(from) && draft.agents.value.includes(to)
    if (!bothAgents || Math.abs(fromY - toY) > SAME_LEVEL_TOLERANCE) {
      showHint(VIEW_COPY.communicationHint)
      return
    }
    draft.link(from, to, 'sync', true)
    selection.selectLine(lineKey({ from, to }))
  }

  function linkStart(agent: Agent): void {
    draft.linkStart(agent)
    selection.selectLine(START_LINE_KEY)
  }

  function linkEnd(from: Agent): void {
    draft.linkEnd(from)
    selection.selectLine(endLineKey(from))
  }

  function removeEdge(edge: FlowEdge): void {
    draft.unlink(edge.from, edge.to)
    selection.clear()
  }

  // Linha do início ou do fim: remover só solta a ponta, que a validação passa a marcar.
  function removeEndpointLine(key: string): void {
    const endNode = endNodeOf(key)
    if (key === START_LINE_KEY) draft.unlinkStart()
    else if (endNode !== null) draft.unlinkEnd(endNode)
    selection.clear()
  }

  function removeLine(key: string): void {
    const edge = lines.edgeOf(key)
    if (edge) removeEdge(edge)
    else removeEndpointLine(key)
  }

  function setLineKind(key: string, kind: LineKind): void {
    const edge = lines.edgeOf(key)
    if (edge) draft.setKind(edge.from, edge.to, kind)
  }

  function setEdgeKind(edge: FlowEdge, kind: LineKind): void {
    draft.setKind(edge.from, edge.to, kind)
  }

  function setExitEvent(key: string, event: WhenEvent): void {
    draft.setMeta(key, { whenEvent: event })
  }

  // Remove o agente do fluxo; as setas ligadas a ele saem e as automáticas são recalculadas.
  function removeFromFlow(agent: Agent): void {
    draft.removeAgent(agent)
    selection.clear()
  }

  function removeSelectedGateway(): void {
    const gateway = selection.selectedGateway.value
    if (gateway === null) return
    draft.removeGateway(gateway.id)
    selection.clear()
  }

  function updateSelectedConfig(patch: Partial<FlowNodeConfig>): void {
    if (selection.selectedNode.value !== null) draft.setConfig(selection.selectedNode.value, patch)
  }

  function makeSelectedLeader(): void {
    if (selection.selectedNode.value !== null) draft.setLeader(selection.selectedNode.value)
  }

  // Delete ou Backspace: tira o que estiver selecionado (gateway, nó ou ligação).
  function removeSelected(): boolean {
    if (selection.selectedGateway.value !== null) removeSelectedGateway()
    else if (selection.selectedNode.value !== null) removeFromFlow(selection.selectedNode.value)
    else if (selection.selectedLineKey.value !== null) removeLine(selection.selectedLineKey.value)
    else return false
    return true
  }

  return {
    hint,
    link,
    linkCommunication,
    linkStart,
    linkEnd,
    removeEdge,
    removeEndpointLine,
    removeLine,
    setLineKind,
    setEdgeKind,
    setExitEvent,
    removeFromFlow,
    removeSelectedGateway,
    updateSelectedConfig,
    makeSelectedLeader,
    removeSelected,
  }
}

export type FlowEditing = ReturnType<typeof useFlowEditing>
