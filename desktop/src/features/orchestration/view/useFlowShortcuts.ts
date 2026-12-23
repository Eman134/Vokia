import { onMounted, onUnmounted } from 'vue'
import type { FlowEditing } from './useFlowEditing'
import type { FlowSave } from './useFlowSave'
import type { FlowSelection } from './useFlowSelection'

const TEXT_FIELD_TAGS: ReadonlySet<string> = new Set(['INPUT', 'TEXTAREA', 'SELECT'])

function isTypingTarget(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && (target.isContentEditable || TEXT_FIELD_TAGS.has(target.tagName))
}

// Delete/Backspace removem selecionado; Escape limpa seleção; Ctrl/Cmd+S salva o fluxo.
export function useFlowShortcuts(selection: FlowSelection, editing: FlowEditing, save?: FlowSave) {
  function onKeydown(event: KeyboardEvent): void {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
      if (save) {
        event.preventDefault()
        if (save.canSave.value) void save.save()
      }
      return
    }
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
