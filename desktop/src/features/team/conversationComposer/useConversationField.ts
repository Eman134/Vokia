import { computed, nextTick, ref, watch } from 'vue'
import { findAgentMentions } from '../agentMentions'
import { useComposerMenus } from '../bar/useComposerMenus'
import { useComposerSubmit } from '../bar/useComposerSubmit'
import { useConnection } from '../useConnection'
import { useRoster } from '../useRoster'
import { draftInserter } from '../composer/draftInsertion'
import { useComposerRecipient } from '../composer/useComposerRecipient'
import { useComposerVoice } from '../composer/useComposerVoice'
import { useHighlightSegments } from '../composer/useHighlightSegments'
import { useInlineAttachments } from '../composer/useInlineAttachments'
import { useFileTrigger } from './useFileTrigger'
import { useTaskCommand } from './useTaskCommand'
import { useWorkspaceFileDrop } from './useWorkspaceFileDrop'

// Liga o rascunho da conversa ao campo: cursor, espelho de destaque, menus, ditado, anexos e arrasto de arquivos.
export function useConversationField(worktreePath: () => string) {
  const connection = useConnection()
  const roster = useRoster()
  const { draft, confirmed, submit, attachments, isThreadDone, editingRequest, cancelQueueEdit } = useComposerSubmit(
    'conversation',
    worktreePath,
  )
  const field = ref<HTMLTextAreaElement>()
  const mirror = ref<HTMLElement>()
  const caret = ref(0)
  const locked = computed(() => connection.checking || isThreadDone.value)

  function syncCaret(): void {
    const element = field.value
    caret.value = element?.selectionStart ?? draft.value.length
    if (mirror.value && element) {
      mirror.value.scrollTop = element.scrollTop
      mirror.value.scrollLeft = element.scrollLeft
    }
  }

  async function placeCaret(position: number): Promise<void> {
    await nextTick()
    field.value?.focus()
    field.value?.setSelectionRange(position, position)
    syncCaret()
  }

  const draftState = { draft, caret, confirmed, placeCaret }
  const menus = useComposerMenus({ draft, caret, confirmed, locked, placeCaret })
  const recipient = useComposerRecipient({ ...draftState, insertAtCaret: menus.insertAtCaret })
  const voice = useComposerVoice(draftState)
  const inline = useInlineAttachments({ draft, placeCaret, attachments, field, disabled: () => isThreadDone.value })
  const highlight = useHighlightSegments(draft, attachments)
  const fileTrigger = useFileTrigger({ draft, caret, placeCaret, menuOpen: menus.menuOpen })
  const taskCommand = useTaskCommand(draft)
  const drop = useWorkspaceFileDrop({ attachments, disabled: () => isThreadDone.value, insertText: draftInserter(draftState) })

  // Menções digitadas à mão também contam como confirmadas, para o destaque e o destinatário andarem juntos.
  watch(draft, (text) => {
    const present = new Set(findAgentMentions(text, roster.agents).map((mention) => mention.agent.id))
    const same = present.size === confirmed.value.size && [...present].every((id) => confirmed.value.has(id))
    if (!same) confirmed.value = present
  })

  watch(editingRequest, (next) => {
    if (next) void placeCaret(draft.value.length)
  })

  function onKeydown(event: KeyboardEvent): void {
    if (menus.menuOpen.value && !taskCommand.match.value) {
      menus.onKeydown(event)
      if (event.defaultPrevented) return
    }
    if (event.key === 'Escape' && editingRequest.value) {
      event.preventDefault()
      cancelQueueEdit()
      return
    }
    // Enter envia, Shift+Enter quebra a linha; durante a composição de acento o Enter confirma a letra, não envia.
    if (event.key !== 'Enter' || event.isComposing || event.shiftKey) return
    event.preventDefault()
    void submit()
  }

  return {
    draft,
    submit,
    attachments,
    isThreadDone,
    editingRequest,
    cancelQueueEdit,
    field,
    mirror,
    locked,
    syncCaret,
    placeCaret,
    onKeydown,
    menus,
    recipient,
    voice,
    inline,
    highlight,
    fileTrigger,
    taskCommand,
    drop,
  }
}
