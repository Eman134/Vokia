import { computed } from 'vue'
import type { GatewayExit } from '../FlowGatewayPanel.vue'
import type { LineEditor } from '../FlowLinePanel.vue'
import { endLineKey, lineKey, START_LINE_KEY } from '../flowGraph'
import { gatewayLabel } from '../gatewayLabels'
import { VIEW_COPY } from '../orchestrationLabels'
import type { FlowDraft } from '../useFlowDraft'
import { useRoster } from '../../team/useRoster'
import type { FlowSelection } from './useFlowSelection'

const END_PREFIX = endLineKey('')
const GATEWAY_ACTIONS = ['delegar', 'devolver'] as const

export function endNodeOf(key: string): string | null {
  return key.startsWith(END_PREFIX) ? key.slice(END_PREFIX.length) : null
}

// Os campos que cada janela de ligação mostra: início e fim têm ação fixa; comunicação só tem limite e instrução.
export function useFlowLineEditors(draft: FlowDraft, selection: FlowSelection) {
  const roster = useRoster()

  function nodeLabel(id: string): string {
    const gateway = draft.gateways.value.find((candidate) => candidate.id === id)
    return gateway === undefined ? roster.nameOf(id) : gatewayLabel(gateway.kind)
  }

  function edgeOf(key: string) {
    return draft.completed.value.manualEdges.find((candidate) => lineKey(candidate) === key)
  }

  function endpointEditor(key: string): LineEditor | null {
    const meta = draft.metas.get(key)
    if (!meta) return null
    if (key === START_LINE_KEY) {
      const leader = draft.completed.value.startAgent
      if (leader === null) return null
      return { key, label: `${VIEW_COPY.flowStart} → ${nodeLabel(leader)}`, meta, kind: null, showEvent: true, showLimit: false, actions: ['delegar'], removable: true }
    }
    const node = endNodeOf(key)!
    return { key, label: `${nodeLabel(node)} → ${VIEW_COPY.flowEnd}`, meta, kind: null, showEvent: true, showLimit: false, actions: ['escalar'], removable: true }
  }

  function editorFor(key: string): LineEditor | null {
    if (key === START_LINE_KEY || endNodeOf(key) !== null) return endpointEditor(key)
    const meta = draft.metas.get(key)
    const edge = edgeOf(key)
    if (!meta || !edge) return null
    const between = draft.agents.value.includes(edge.from) && draft.agents.value.includes(edge.to)
    const communication = edge.communication === true
    return {
      key,
      label: `${nodeLabel(edge.from)} → ${nodeLabel(edge.to)}`,
      meta,
      kind: between && !communication ? edge.kind : null,
      showEvent: !communication,
      showLimit: true,
      actions: communication ? [] : GATEWAY_ACTIONS,
      removable: true,
    }
  }

  const lineEditors = computed<LineEditor[]>(() => {
    const editor = selection.editingLine.value === null ? null : editorFor(selection.editingLine.value)
    return editor === null ? [] : [editor]
  })

  const endEditors = computed<LineEditor[]>(() =>
    draft.completed.value.endAgents.map((node) => editorFor(endLineKey(node))).filter((editor): editor is LineEditor => editor !== null),
  )

  // Saídas do gateway selecionado: as linhas que saem dele e, se ligado, o fim; cada uma com o evento e se é a padrão.
  const gatewayExits = computed<GatewayExit[]>(() => {
    const gateway = selection.selectedGateway.value
    if (gateway === null) return []
    const exits: GatewayExit[] = []
    for (const edge of draft.completed.value.manualEdges.filter((candidate) => candidate.from === gateway.id)) {
      const meta = draft.metas.get(lineKey(edge))
      if (meta) exits.push({ key: lineKey(edge), label: roster.nameOf(edge.to), whenEvent: meta.whenEvent, isDefault: meta.isDefault })
    }
    const endMeta = draft.metas.get(endLineKey(gateway.id))
    if (draft.completed.value.endAgents.includes(gateway.id) && endMeta) {
      exits.push({ key: endLineKey(gateway.id), label: VIEW_COPY.flowEnd, whenEvent: endMeta.whenEvent, isDefault: endMeta.isDefault })
    }
    return exits
  })

  return { lineEditors, endEditors, gatewayExits, edgeOf }
}

export type FlowLineEditors = ReturnType<typeof useFlowLineEditors>
