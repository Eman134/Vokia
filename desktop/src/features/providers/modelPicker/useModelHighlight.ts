import { computed, ref, watch } from 'vue'
import type { ReasoningEffort } from '../../team/teamApi'
import { normalizeReasoningEffort, stripModelEffortSuffix, type CollapsedModelItem } from '../providerModelCatalog'
import { modelKey } from './modelKey'
import type { PickerCatalog } from './usePickerCatalog'

// Modelo destacado pelo teclado e esforço escolhido por modelo antes de confirmar.
export function useModelHighlight(catalog: PickerCatalog, selectedEffort: () => ReasoningEffort | null) {
  const highlightedKey = ref<string | null>(null)
  const pendingEfforts = ref<Record<string, ReasoningEffort>>({})

  const highlighted = computed(() => catalog.selectableModels.value.find((item) => modelKey(item) === highlightedKey.value) ?? null)

  // Mantém o destaque se o modelo ainda está na lista; senão vai para o ativo ou o primeiro.
  function sync(): void {
    const list = catalog.selectableModels.value
    if (list.some((item) => modelKey(item) === highlightedKey.value)) return
    const fallback = list.find((item) => item.isActive) ?? list[0]
    highlightedKey.value = fallback ? modelKey(fallback) : null
  }

  watch(catalog.selectableModels, sync)

  function move(delta: -1 | 1): void {
    const list = catalog.selectableModels.value
    if (list.length === 0) return
    const current = list.findIndex((item) => modelKey(item) === highlightedKey.value)
    const next = current < 0 ? 0 : (current + delta + list.length) % list.length
    highlightedKey.value = modelKey(list[next])
  }

  // Esforço do modelo ativo vem da escolha salva ou do sufixo do id; dos outros, do padrão do modelo.
  function activeEffort(item: CollapsedModelItem): ReasoningEffort | null {
    const explicit = normalizeReasoningEffort(selectedEffort())
    if (explicit && item.supportedEfforts.includes(explicit)) return explicit
    const current = catalog.currentModel.value
    const fromSuffix = current ? stripModelEffortSuffix(current, catalog.source.value?.effort).effort : null
    return fromSuffix && item.supportedEfforts.includes(fromSuffix) ? fromSuffix : null
  }

  function effortFor(item: CollapsedModelItem): ReasoningEffort | null {
    if (item.supportedEfforts.length === 0) return null
    const pending = pendingEfforts.value[modelKey(item)]
    if (pending && item.supportedEfforts.includes(pending)) return pending
    return (item.isActive ? activeEffort(item) : null) ?? item.defaultEffort
  }

  function setEffort(item: CollapsedModelItem, effort: ReasoningEffort): void {
    pendingEfforts.value = { ...pendingEfforts.value, [modelKey(item)]: effort }
  }

  function reset(): void {
    pendingEfforts.value = {}
    sync()
  }

  return { highlightedKey, highlighted, sync, move, effortFor, setEffort, reset }
}

export type ModelHighlight = ReturnType<typeof useModelHighlight>
