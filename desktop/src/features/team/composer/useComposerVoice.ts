import { computed, ref } from 'vue'
import type { Attachment } from '../../attachments/attachmentsApi'
import { getWhisperStatus, transcribeAudio } from '../../transcription/transcriptionApi'
import { useVoiceRecorder } from '../../transcription/useVoiceRecorder'
import type { ComposerDraft } from './composerTypes'
import { draftInserter } from './draftInsertion'

const ENDS_WITH_SPACE = /\s$/

// Ditado ao vivo e transcrição de áudio anexado: os dois inserem o texto falado onde está o cursor.
export function useComposerVoice(input: Pick<ComposerDraft, 'draft' | 'caret' | 'placeCaret'>) {
  const { draft } = input
  const insertSpoken = draftInserter(input)
  const voice = useVoiceRecorder()
  const transcribingId = ref<string | null>(null)
  const needsSpaceBeforeLive = computed(() => draft.value.length > 0 && !ENDS_WITH_SPACE.test(draft.value))

  async function transcribeAttachment(attachment: Attachment): Promise<void> {
    if (transcribingId.value) return
    transcribingId.value = attachment.id
    try {
      if (!(await getWhisperStatus()).ready) {
        voice.needsSetup.value = true
        return
      }
      const { text } = await transcribeAudio({ attachmentId: attachment.id })
      if (text.trim()) insertSpoken(text)
    } catch (error) {
      voice.error.value = error instanceof Error ? error.message : String(error)
    } finally {
      transcribingId.value = null
    }
  }

  async function toggleMicrophone(): Promise<void> {
    if (voice.state.value === 'idle') {
      await voice.start()
      return
    }
    if (voice.state.value !== 'recording') return
    const spoken = await voice.stop()
    if (spoken) insertSpoken(spoken)
  }

  return { voice, transcribingId, needsSpaceBeforeLive, transcribeAttachment, toggleMicrophone }
}
