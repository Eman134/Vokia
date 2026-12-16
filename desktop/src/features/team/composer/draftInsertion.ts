import { insertDictationText } from '../../transcription/useVoiceRecorder'
import type { ComposerDraft } from './composerTypes'

// Insere texto no cursor com o espaçamento do ditado e devolve o foco ao campo logo depois do trecho.
export function draftInserter({ draft, caret, placeCaret }: Pick<ComposerDraft, 'draft' | 'caret' | 'placeCaret'>) {
  return (text: string): void => {
    const { nextDraft, nextCaret } = insertDictationText(draft.value, caret.value, text)
    draft.value = nextDraft
    caret.value = nextCaret
    void placeCaret(nextCaret)
  }
}
