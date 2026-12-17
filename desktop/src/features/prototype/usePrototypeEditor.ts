import { computed, ref, shallowRef } from 'vue'
import { defineStore } from 'pinia'
import type { ArtifactVersion } from '../artifacts/artifactApi'
import type { DEVICE_PRESETS } from './prototypeTypes'

export type PrototypeTool = 'interact' | 'pan'
export type DevicePreset = (typeof DEVICE_PRESETS)[number]

export type PrototypePlacement = 'main' | 'panel'
export type PrototypePanel = 'layers' | 'history'

export interface PrototypeEditorActions {
  addFrame: (preset: DevicePreset) => void
  copyHtml: () => void
  createCard: () => void
  resetCamera: () => void
  closeEditBox: () => void
  exportHtml: () => void
}

export const ZOOM_MIN = 0.25
export const ZOOM_MAX = 2
export const ZOOM_STEP = 0.15
export const ZOOM_INITIAL = 1
export const ZOOM_RESET = 0.85

function clampZoom(value: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(value * 100) / 100))
}

// O canvas mora no painel ou na página de artefatos; as ações moram na barra de ação. Este store é o que os une.
export const usePrototypeEditor = defineStore('prototypeEditor', () => {
  const tool = ref<PrototypeTool>('pan')
  const zoom = ref(ZOOM_INITIAL)
  const showSliders = ref(false)
  const attachedId = ref<symbol | null>(null)
  const attachedPlacement = ref<PrototypePlacement | null>(null)
  const documentId = ref<string | null>(null)
  const actions = shallowRef<PrototypeEditorActions | null>(null)
  const panel = ref<PrototypePanel | null>(null)
  // Versão aberta para comparar lado a lado com o estado atual.
  const comparing = shallowRef<ArtifactVersion | null>(null)

  const active = computed(() => actions.value !== null)
  // A aba principal manda: com um protótipo nela, o painel não abre nenhum.
  const mainDocumentId = computed(() => (attachedPlacement.value === 'main' ? documentId.value : null))

  function attach(id: symbol, handlers: PrototypeEditorActions, target: { placement: PrototypePlacement; documentId: string }): void {
    attachedId.value = id
    attachedPlacement.value = target.placement
    documentId.value = target.documentId
    actions.value = handlers
  }

  // Dois canvas podem coexistir por um instante ao trocar de aba: só quem está ligado solta a ligação.
  function detach(id: symbol): void {
    if (attachedId.value !== id) return
    attachedId.value = null
    attachedPlacement.value = null
    documentId.value = null
    actions.value = null
    showSliders.value = false
    panel.value = null
    comparing.value = null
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

  return { tool, zoom, showSliders, panel, comparing, active, mainDocumentId, actions, attach, detach, setTool, zoomBy, togglePanel }
})
