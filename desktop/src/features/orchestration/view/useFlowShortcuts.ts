import { onMounted, onUnmounted } from 'vue'
import type { FlowEditing } from './useFlowEditing'
import type { FlowSelection } from './useFlowSelection'

const TEXT_FIELD_TAGS: ReadonlySet<string> = new Set(['INPUT', 'TEXTAREA', 'SELECT'])

function isTypingTarget(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && (target.isContentEditable || TEXT_FIELD_TAGS.has(target.tagName))
}

// Delete ou Backspace tiram o que está selecionado, exceto num campo de texto; Escape limpa a seleção.
export function useFlowShortcuts(selection: FlowSelection, editing: FlowEditing) {
  function onKeydown(event: KeyboardEvent): void {
    if (event.key === 'Delete' || event.key === 'Backspace') {
      if (!isTypingTarget(event.target) && editing.removeSelected()) event.preventDefault()
      return
    }
    if (event.key !== 'Escape' || !selection.hasAnything.value) return
    event.preventDefault()
    selection.clear()
  }

  onMounted(() => window.addEventListener('keydown', onKeydown))
  onUnmounted(() => window.removeEventListener('keydown', onKeydown))
}
