import { computed, type Ref } from 'vue'
import { insertAttachmentMarkers, removeAttachmentMarker, unplacedAttachments } from '../../attachments/useComposerAttachments'
import { useAttachmentPreviews } from '../../attachments/useAttachmentPreviews'
import { tokenStartEndingAt } from '../composerMentions'
import type { ComposerAttachments, ComposerDraft } from './composerTypes'

interface InlineAttachmentsInput extends Pick<ComposerDraft, 'draft' | 'placeCaret'> {
  attachments: ComposerAttachments
  field: Ref<HTMLInputElement | HTMLTextAreaElement | null | undefined>
  disabled: () => boolean
}

function clipboardFiles(event: ClipboardEvent): File[] {
  const direct = Array.from(event.clipboardData?.files ?? [])
  if (direct.length > 0) return direct
  return Array.from(event.clipboardData?.items ?? [])
    .filter((item) => item.kind === 'file')
    .map((item) => item.getAsFile())
    .filter((file): file is File => file !== null)
}

// Anexos que moram dentro do texto como marcadores: colar, prévia, remoção e Backspace no início do campo.
export function useInlineAttachments({ draft, placeCaret, attachments, field, disabled }: InlineAttachmentsInput) {
  const items = () => attachments.attachments.value
  const { previews, expanded } = useAttachmentPreviews(items)
  const leading = computed(() => unplacedAttachments(draft.value, items()))

  function previewSrcOf(id: string): string | null {
    const path = items().find((item) => item.id === id)?.path
    return path ? (previews.value[path] ?? null) : null
  }

  function expand(id: string): void {
    expanded.value = items().find((item) => item.id === id) ?? null
  }

  function removeInline(id: string, name: string): void {
    draft.value = removeAttachmentMarker(draft.value, name)
    void attachments.remove(id)
  }

  // Só intercepta quando há arquivo (ex.: print ou arquivo copiado); colar texto segue o caminho padrão do campo.
  async function onPaste(event: ClipboardEvent): Promise<void> {
    if (disabled()) return
    const files = clipboardFiles(event)
    if (files.length === 0) return
    event.preventDefault()
    const start = field.value?.selectionStart ?? draft.value.length
    const end = field.value?.selectionEnd ?? start
    const originKey = attachments.draftKey.value
    const saved = await attachments.addFiles(files)
    if (saved.length === 0 || attachments.draftKey.value !== originKey) return
    const next = insertAttachmentMarkers(draft.value, start, end, saved)
    draft.value = next.text
    await placeCaret(next.caret)
  }

  function onBackspace(event: KeyboardEvent): void {
    const input = field.value
    if (!input || input.selectionStart === null || input.selectionStart !== input.selectionEnd) return
    if (input.selectionStart > 0) {
      // Só seleciona o token: o Backspace nativo apaga e o desfazer do campo continua funcionando.
      const start = tokenStartEndingAt(draft.value, input.selectionStart)
      if (start !== null) input.setSelectionRange(start, input.selectionStart)
      return
    }
    const last = items().at(-1)
    if (!last) return
    event.preventDefault()
    void attachments.remove(last.id)
  }

  return { previews, expanded, leading, previewSrcOf, expand, removeInline, onPaste, onBackspace }
}
