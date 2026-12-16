import { ref } from 'vue'
import { readStoredNumber, writeStored } from './storedPreference'

export type WorkspaceEditorLayout = 'hidden' | 'split' | 'full' | 'collapsed'

const EDITOR_WIDTH_KEY = 'vokia.workspaceTree.editorWidthPct'
const DEFAULT_EDITOR_WIDTH_PCT = 52
const MIN_EDITOR_WIDTH_PCT = 30
const MAX_EDITOR_WIDTH_PCT = 78
const WIDTH_PRECISION = 10

export function useEditorLayout() {
  const editorLayout = ref<WorkspaceEditorLayout>('hidden')
  const editorWidthPct = ref(readStoredNumber(EDITOR_WIDTH_KEY, DEFAULT_EDITOR_WIDTH_PCT, MIN_EDITOR_WIDTH_PCT, MAX_EDITOR_WIDTH_PCT))

  // Abrir um arquivo com o editor escondido ou recolhido traz o editor de volta lado a lado.
  function reveal(): void {
    if (editorLayout.value === 'hidden' || editorLayout.value === 'collapsed') editorLayout.value = 'split'
  }

  function setEditorWidthPct(next: number): void {
    const rounded = Math.round(next * WIDTH_PRECISION) / WIDTH_PRECISION
    editorWidthPct.value = Math.max(MIN_EDITOR_WIDTH_PCT, Math.min(MAX_EDITOR_WIDTH_PCT, rounded))
    writeStored(EDITOR_WIDTH_KEY, String(editorWidthPct.value))
  }

  return { editorLayout, editorWidthPct, reveal, setEditorWidthPct }
}

export type EditorLayout = ReturnType<typeof useEditorLayout>
