import { ref, watch, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { useBacklog } from '../../backlog/useBacklog'
import { useProjects } from '../../projects/useProjects'
import { composerDraftKey, useConversationDrafts } from '../../team/useConversationDrafts'
import { useFeed } from '../../team/useFeed'
import { splitFileName } from '../filePresentation'
import { useWorkspaceTree } from '../useWorkspaceTree'
import type { EditorSession } from './useEditorSession'

const POPOVER_WIDTH_PX = 260
const POPOVER_MIN_TOP_PX = 48
const POPOVER_EDGE_PX = 12
const POPOVER_LIFT_PX = 42
const TEXTAREA_INSET_PX = 24

export interface CodeSelection {
  text: string
  x: number
  y: number
}

// Trecho selecionado no texto do arquivo, com o atalho para levá-lo ao Work ou a um card novo.
export function useCodeSelection(session: EditorSession, body: Ref<HTMLElement | undefined>, editor: Ref<HTMLTextAreaElement | undefined>) {
  const { t } = useI18n()
  const tree = useWorkspaceTree()
  const navigation = useNavigation()
  const backlog = useBacklog()
  const projects = useProjects()
  const feed = useFeed()
  const drafts = useConversationDrafts()
  const selection = ref<CodeSelection | null>(null)

  watch(() => tree.activeFilePath, () => (selection.value = null))

  function fromTextarea(element: HTMLTextAreaElement): CodeSelection | null {
    const text = element.value.slice(element.selectionStart ?? 0, element.selectionEnd ?? 0).trim()
    if (!text) return null
    const rect = element.getBoundingClientRect()
    return {
      text,
      x: Math.min(rect.left + TEXTAREA_INSET_PX, window.innerWidth - POPOVER_WIDTH_PX),
      y: Math.max(POPOVER_MIN_TOP_PX, rect.top + POPOVER_EDGE_PX),
    }
  }

  function fromDocument(): CodeSelection | null {
    const current = window.getSelection()
    const text = current?.toString().trim() ?? ''
    if (!text || !current || current.rangeCount === 0 || !body.value?.contains(current.anchorNode)) return null
    const rect = current.getRangeAt(0).getBoundingClientRect()
    return {
      text,
      x: Math.max(POPOVER_EDGE_PX, Math.min(rect.left, window.innerWidth - POPOVER_WIDTH_PX)),
      y: Math.max(POPOVER_MIN_TOP_PX, rect.top - POPOVER_LIFT_PX),
    }
  }

  function capture(): void {
    if (session.tab.value !== 'file') {
      selection.value = null
      return
    }
    selection.value = session.editing.value && editor.value ? fromTextarea(editor.value) : fromDocument()
  }

  function snippetBlock(path: string, snippet: string): string {
    return t('workspaceTree.selection.snippetBlock', { path, lang: session.ext.value, snippet })
  }

  function take(): { path: string; snippet: string } | null {
    const path = tree.activeFilePath
    const snippet = selection.value?.text
    selection.value = null
    return path && snippet ? { path, snippet } : null
  }

  function sendToWork(): void {
    const taken = take()
    if (!taken) return
    const key = composerDraftKey('conversation', projects.selected?.id, feed.screen)
    const existing = drafts.getText(key).trim()
    const block = snippetBlock(taken.path, taken.snippet)
    drafts.setText(key, existing ? `${existing}\n\n${block}\n` : `${block}\n`)
    if (tree.editorLayout === 'full') tree.setEditorLayout('split')
    navigation.openConversation()
  }

  function createCard(): void {
    const taken = take()
    if (!taken) return
    const { stem, ext } = splitFileName(taken.path)
    backlog.startRequest({
      title: stem ? t('workspaceTree.selection.cardTitle', { file: `${stem}${ext}` }) : taken.path,
      description: snippetBlock(taken.path, taken.snippet),
    })
  }

  return { selection, capture, sendToWork, createCard }
}
