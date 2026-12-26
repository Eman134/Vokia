import { computed, ref } from 'vue'
import type { Agent } from '../../team/events'
import { START_LINE_KEY } from '../flowGraph'
import type { FlowDraft } from '../useFlowDraft'

export type FlowPoint = { x: number; y: number }

type Selection = { kind: 'node'; id: Agent } | { kind: 'line'; key: string } | { kind: 'gateway'; id: string }

// O que está selecionado no desenho e quais janelas e menus flutuantes estão abertos por causa disso.
export function useFlowSelection(draft: FlowDraft) {
  const selection = ref<Selection | null>(null)
  const group = ref<Agent[]>([])
  const editingLine = ref<string | null>(null)
  const editingEnd = ref(false)
  const nodeActionMenu = ref<({ agent: Agent } & FlowPoint) | null>(null)
  const nodeConfigOpen = ref(false)
  const alignMenuPoint = ref<FlowPoint | null>(null)

  const selectedNode = computed<Agent | null>(() => (selection.value?.kind === 'node' ? selection.value.id : null))
  const selectedLineKey = computed<string | null>(() => (selection.value?.kind === 'line' ? selection.value.key : null))
  const selectedGateway = computed(() => {
    const current = selection.value
    return current?.kind === 'gateway' ? (draft.gateways.value.find((gateway) => gateway.id === current.id) ?? null) : null
  })
  const hasAnything = computed(() => selection.value !== null || group.value.length > 0 || editingEnd.value)

  function closeMenus(): void {
    nodeActionMenu.value = null
    nodeConfigOpen.value = false
    alignMenuPoint.value = null
  }

  function clear(): void {
    selection.value = null
    group.value = []
    editingLine.value = null
    editingEnd.value = false
    closeMenus()
  }

  function selectLine(key: string): void {
    selection.value = { kind: 'line', key }
    group.value = []
  }

  // Clicar numa ligação existente abre a janela dela; criar uma ligação só a deixa selecionada.
  function openLine(key: string): void {
    selectLine(key)
    editingLine.value = key
  }

  function selectEndpoint(which: 'start' | 'end'): void {
    clear()
    if (which === 'end') editingEnd.value = true
    else if (draft.completed.value.startAgent !== null) openLine(START_LINE_KEY)
  }

  function selectGateway(id: string): void {
    closeMenus()
    selection.value = { kind: 'gateway', id }
    group.value = []
  }

  // Sem Shift, o nó vira a seleção única: com o ponto do clique abre o "Configurar" ali, sem ponto abre a configuração.
  function selectSingle(agent: Agent, point?: FlowPoint): void {
    alignMenuPoint.value = null
    group.value = [agent]
    nodeConfigOpen.value = point === undefined
    nodeActionMenu.value = point ? { agent, ...point } : null
  }

  // Shift acrescenta ou tira o nó do grupo; com dois ou mais, aparece o menu de alinhar perto do mouse.
  function toggleInGroup(agent: Agent, point?: FlowPoint): void {
    nodeActionMenu.value = null
    nodeConfigOpen.value = false
    group.value = group.value.includes(agent) ? group.value.filter((member) => member !== agent) : [...group.value, agent]
    alignMenuPoint.value = group.value.length >= 2 && point ? point : null
  }

  function select(agent: Agent, additive: boolean, point?: FlowPoint): void {
    if (draft.gateways.value.some((gateway) => gateway.id === agent)) {
      selectGateway(agent)
      return
    }
    selection.value = { kind: 'node', id: agent }
    if (additive) toggleInGroup(agent, point)
    else selectSingle(agent, point)
  }

  // Realça um nó no canvas sem abrir a gaveta de configuração (útil ao adicionar com 1 clique da paleta).
  function highlight(id: string): void {
    closeMenus()
    editingLine.value = null
    editingEnd.value = false
    if (draft.gateways.value.some((gateway) => gateway.id === id)) {
      selection.value = { kind: 'gateway', id }
      group.value = []
      return
    }
    selection.value = { kind: 'node', id }
    group.value = [id]
  }

  function openNodeConfig(): void {
    if (!nodeActionMenu.value) return
    selection.value = { kind: 'node', id: nodeActionMenu.value.agent }
    nodeActionMenu.value = null
    nodeConfigOpen.value = true
  }

  // Seleção por quadrado: os nós dentro dele viram o grupo; o nó de configuração sai.
  function marquee(agents: Agent[], point?: FlowPoint): void {
    selection.value = null
    nodeActionMenu.value = null
    nodeConfigOpen.value = false
    group.value = agents
    alignMenuPoint.value = agents.length >= 2 && point ? point : null
  }

  return {
    group,
    editingLine,
    editingEnd,
    nodeActionMenu,
    nodeConfigOpen,
    alignMenuPoint,
    selectedNode,
    selectedLineKey,
    selectedGateway,
    hasAnything,
    clear,
    selectLine,
    openLine,
    selectEndpoint,
    select,
    highlight,
    openNodeConfig,
    marquee,
  }
}

export type FlowSelection = ReturnType<typeof useFlowSelection>
