import { computed, watch, type ComputedRef } from 'vue'
import type { Attachment } from '../attachments/attachmentsApi'
import { useComposerAttachments } from '../attachments/useComposerAttachments'
import { parseEditableQueueText, type EditableQueueText } from './queueItemText'
import { useConversationDrafts } from './useConversationDrafts'

export interface QueueEditTarget {
  id: number
  text: string
  projectId: number | null
  attachments: readonly Attachment[]
}

interface UseQueueEditDraftOptions<T extends QueueEditTarget> {
  baseDraftKey: ComputedRef<string>
  editingItem: ComputedRef<T | null>
  isStillEditing: (id: number) => boolean
  keyPrefix?: string
  onCancel: (id: number) => void
  onFocus?: (caret: number) => void
}

export function queueEditDraftKey(id: number, prefix?: string): string {
  return prefix ? `queue-edit:${prefix}:${id}` : `queue-edit:${id}`
}

// Mantido fora da instância do composable para sobreviver à desmontagem do composer (ex.: ir a Tasks e voltar).
const parsedByKey = new Map<string, EditableQueueText>()

// Isola o texto e os anexos de cada item em edição em sua própria chave (`queue-edit:<id>`),
// preservando tanto o rascunho da conversa quanto o progresso da edição ao trocar de tela.
export function useQueueEditDraft<T extends QueueEditTarget>(options: UseQueueEditDraftOptions<T>) {
  const draftsStore = useConversationDrafts()
  const activeKey = computed(() => {
    const active = options.editingItem.value
    return active ? queueEditDraftKey(active.id, options.keyPrefix) : options.baseDraftKey.value
  })
  const composer = useComposerAttachments(activeKey)

  // O pedido na fila referencia o arquivo até a edição ser salva; apagar antes quebraria o cancelar.
  async function remove(id: string): Promise<void> {
    if (options.editingItem.value?.attachments.some((attachment) => attachment.id === id)) {
      composer.detach(id)
      return
    }
    await composer.remove(id)
  }

  const attachments = { ...composer, remove }

  function clearEditDraft(id: number): void {
    const key = queueEditDraftKey(id, options.keyPrefix)
    parsedByKey.delete(key)
    draftsStore.clear(key)
    attachments.replace([], null, key)
  }

  watch(
    options.editingItem,
    (next, prev) => {
      if (prev && prev.id !== next?.id && !options.isStillEditing(prev.id)) {
        clearEditDraft(prev.id)
      }
      if (!next) return
      const key = queueEditDraftKey(next.id, options.keyPrefix)
      if (!parsedByKey.has(key)) {
        const parsed = parseEditableQueueText(next.text)
        parsedByKey.set(key, parsed)
        draftsStore.setText(key, parsed.text)
        attachments.replace(next.attachments, next.projectId, key)
      }
      options.onFocus?.(draftsStore.getText(key).length)
    },
    { immediate: true },
  )

  function parsedFor(id: number): EditableQueueText | null {
    const key = queueEditDraftKey(id, options.keyPrefix)
    const cached = parsedByKey.get(key)
    if (cached) return cached
    const active = options.editingItem.value
    if (active?.id !== id) return null
    const parsed = parseEditableQueueText(active.text)
    parsedByKey.set(key, parsed)
    return parsed
  }

  function cancelEdit(): void {
    const active = options.editingItem.value
    if (!active) return
    clearEditDraft(active.id)
    options.onCancel(active.id)
  }

  return {
    draftKey: activeKey,
    attachments,
    parsedFor,
    clearEditDraft,
    cancelEdit,
  }
}
