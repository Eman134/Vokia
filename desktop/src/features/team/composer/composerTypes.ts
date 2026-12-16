import type { Ref } from 'vue'
import type { useComposerAttachments } from '../../attachments/useComposerAttachments'
import type { Agent } from '../events'

export type ComposerAttachments = ReturnType<typeof useComposerAttachments>

// O que todo campo de composição expõe para os composables que editam o rascunho.
export interface ComposerDraft {
  draft: Ref<string>
  caret: Ref<number>
  confirmed: Ref<Set<Agent>>
  placeCaret: (position: number) => Promise<void>
}
