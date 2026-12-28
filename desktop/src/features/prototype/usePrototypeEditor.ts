import { computed, ref, shallowRef, watch } from 'vue'
import { defineStore } from 'pinia'
import type { ArtifactVersion } from '../artifacts/artifactApi'
import { savePrototypeMode } from '../permissions/executionModeApi'
import { useProjects } from '../projects/useProjects'
import type { Agent } from '../team/events'
import type { HtmlElementSelection, PrototypeArea } from './prototypeHtmlBridge'
import type { DEVICE_PRESETS } from './prototypeTypes'

export type PrototypeTool = 'interact' | 'select' | 'pan'
export type DevicePreset = (typeof DEVICE_PRESETS)[number]

export type PrototypePlacement = 'main' | 'panel'
export type PrototypePanel = 'layers' | 'history'

export interface PrototypeEditorActions {
  requestFrame: (preset: DevicePreset) => void
  createCard: () => void
  fitView: () => void
  autoArrange: () => void
  closeEditBox: () => void
  exportZip: () => void
}

// Pedido digitado na ActionBar com um protótipo aberto: vai ao agente dele, com o link do protótipo.
export interface PrototypeBarTarget {
  documentId: string
  title: string
  assignee: Agent | null
  itemId?: string | null
  originRoomId?: string | null
}

export const ZOOM_MIN = 0.05
export const ZOOM_MAX = 2
export const ZOOM_STEP = 0.15
const ZOOM_INITIAL = 1

export function clampZoom(value: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(value * 100) / 100))
}

// O canvas mora no painel ou na página de artefatos; as ações moram na barra de ação. Este store é o que os une.
export const usePrototypeEditor = defineStore('prototypeEditor', () => {
  const tool = ref<PrototypeTool>('interact')
  const zoom = ref(ZOOM_INITIAL)
  const attachedId = ref<symbol | null>(null)
  const attachedPlacement = ref<PrototypePlacement | null>(null)
  const documentId = ref<string | null>(null)
  const documentTitle = ref('')
  const originItemId = ref<string | null>(null)
  const originRoomId = ref<string | null>(null)
  // Projeto a que o protótipo aberto pertence (o selecionado ao abri-lo); serve de fallback para o trilho de páginas.
  const projectId = ref<number | null>(null)
  // Quem criou ou alterou por último; o canvas mantém isto em dia.
  const assignee = ref<Agent | null>(null)
  const actions = shallowRef<PrototypeEditorActions | null>(null)
  const panel = ref<PrototypePanel | null>(null)
  // Largura do painel aberto à direita do canvas (0 sem painel); a página afasta o botão Voltar por ela.
  const sidePanelRem = ref(0)
  // Faixa do canvas coberta pela ilha de páginas; App.vue a informa para o enquadramento desviar dela.
  const coveredRightPx = ref(0)
  // Versão aberta para comparar lado a lado com o estado atual.
  const comparing = shallowRef<ArtifactVersion | null>(null)
  // Elementos selecionados no canvas atual; usados por chamadas de voz para resolver "isso"/"esse botão".
  const selectedElements = shallowRef<readonly HtmlElementSelection[]>([])
  const selectedArea = shallowRef<PrototypeArea | null>(null)

  const projects = useProjects()
  const active = computed(() => actions.value !== null)
  watch(
    () => [projects.selected?.id ?? null, active.value] as const,
    ([projectId, isActive], prev) => {
      const prevProjectId = prev?.[0] ?? null
      if (prevProjectId !== null && prevProjectId !== projectId && prev?.[1]) {
        void savePrototypeMode(prevProjectId, false).catch(() => undefined)
      }
      if (projectId !== null) {
        void savePrototypeMode(projectId, isActive).catch(() => undefined)
      }
    },
    { immediate: true },
  )
  // A aba principal manda: com um protótipo nela, o painel não abre nenhum.
  const mainDocumentId = computed(() => (attachedPlacement.value === 'main' ? documentId.value : null))
  const inPanel = computed(() => attachedPlacement.value === 'panel')
  const barTarget = computed<PrototypeBarTarget | null>(() =>
    active.value && documentId.value
      ? {
          documentId: documentId.value,
          title: documentTitle.value,
          assignee: assignee.value,
          itemId: originItemId.value,
          originRoomId: originRoomId.value,
        }
      : null,
  )

  function attach(
    id: symbol,
    handlers: PrototypeEditorActions,
    target: {
      placement: PrototypePlacement
      documentId: string
      title: string
      itemId?: string | null
      originRoomId?: string | null
    },
  ): void {
    attachedId.value = id
    attachedPlacement.value = target.placement
    documentId.value = target.documentId
    documentTitle.value = target.title
    originItemId.value = target.itemId ?? null
    originRoomId.value = target.originRoomId ?? null
    projectId.value = projects.selected?.id ?? null
    actions.value = handlers
  }

  // Dois canvas podem coexistir por um instante ao trocar de aba: só quem está ligado solta a ligação.
  function detach(id: symbol): void {
    if (attachedId.value !== id) return
    attachedId.value = null
    attachedPlacement.value = null
    documentId.value = null
    documentTitle.value = ''
    originItemId.value = null
    originRoomId.value = null
    projectId.value = null
    assignee.value = null
    actions.value = null
    panel.value = null
    sidePanelRem.value = 0
    comparing.value = null
    selectedElements.value = []
    selectedArea.value = null
  }

  function togglePanel(next: PrototypePanel): void {
    panel.value = panel.value === next ? null : next
  }

  function setTool(next: PrototypeTool): void {
    tool.value = next
    actions.value?.closeEditBox()
  }

  function zoomBy(delta: number): void {
    zoom.value = clampZoom(zoom.value + delta)
  }

  return {
    tool,
    zoom,
    projectId,
    panel,
    sidePanelRem,
    coveredRightPx,
    comparing,
    selectedElements,
    selectedArea,
    assignee,
    active,
    mainDocumentId,
    inPanel,
    barTarget,
    actions,
    attach,
    detach,
    setTool,
    zoomBy,
    togglePanel,
  }
})
