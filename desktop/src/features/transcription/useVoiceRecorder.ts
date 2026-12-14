import { computed, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  getWhisperStatus,
  transcribeAudio,
  type WhisperStatus,
} from './transcriptionApi'
import {
  computeRms,
  downsampleTo16k,
  encodeWavPcm16,
  TARGET_SAMPLE_RATE,
  uint8ArrayToBase64,
} from './wavEncoder'

export type VoiceRecorderState = 'idle' | 'recording' | 'transcribing'

export interface LiveDictationWord {
  id: number
  text: string
  committed: boolean
}

export function insertDictationText(
  draft: string,
  caret: number,
  spoken: string,
): { nextDraft: string; nextCaret: number } {
  const cleaned = spoken.trim()
  if (!cleaned) return { nextDraft: draft, nextCaret: caret }
  const clamped = Math.max(0, Math.min(caret, draft.length))
  const before = draft.slice(0, clamped)
  const after = draft.slice(clamped)
  const needsLeadingSpace = before.length > 0 && !/\s$/.test(before)
  const needsTrailingSpace = after.length > 0 && !/^\s/.test(after)
  const inserted = `${needsLeadingSpace ? ' ' : ''}${cleaned}${needsTrailingSpace ? ' ' : ''}`
  return {
    nextDraft: `${before}${inserted}${after}`,
    nextCaret: before.length + inserted.length,
  }
}

const STREAM_INTERVAL_MS = 1200
const MIN_CHUNK_SAMPLES = TARGET_SAMPLE_RATE * 0.45 // 450 ms
const MAX_WINDOW_SAMPLES = TARGET_SAMPLE_RATE * 8 // 8 s before committing
const PAUSE_COMMIT_MS = 850
const SPEECH_RMS_THRESHOLD = 0.0025
const MIN_FINAL_SAMPLES = Math.floor(TARGET_SAMPLE_RATE * 0.2)
const SCRIPT_BUFFER_SIZE = 4096

function mergeFloatChunks(chunks: Float32Array[]): Float32Array {
  let total = 0
  for (const c of chunks) total += c.length
  const out = new Float32Array(total)
  let offset = 0
  for (const c of chunks) {
    out.set(c, offset)
    offset += c.length
  }
  return out
}

function splitWords(text: string): string[] {
  return text.trim().split(/\s+/).filter(Boolean)
}

export function useVoiceRecorder() {
  const { t } = useI18n()

  const state = ref<VoiceRecorderState>('idle')
  const elapsedSeconds = ref(0)
  const audioLevel = ref(0)
  const error = ref<string | null>(null)
  const needsSetup = ref(false)
  const committedWords = ref<LiveDictationWord[]>([])
  const partialWords = ref<LiveDictationWord[]>([])

  const liveWords = computed<LiveDictationWord[]>(() => [
    ...committedWords.value,
    ...partialWords.value,
  ])

  const liveText = computed(() =>
    liveWords.value.map((w) => w.text).join(' ').trim(),
  )

  let nextWordId = 1
  let stream: MediaStream | null = null
  let audioCtx: AudioContext | null = null
  let sourceNode: MediaStreamAudioSourceNode | null = null
  let processorNode: ScriptProcessorNode | null = null
  let elapsedTimer: ReturnType<typeof setInterval> | null = null
  let streamTimer: ReturnType<typeof setInterval> | null = null

  let pcmChunks: Float32Array[] = []
  let pcmSampleCount = 0
  let speechDetectedInWindow = false
  let lastSpeechAt = 0
  let inFlightChunk = false
  let livePreviewEnabled = true
  let sessionCancelled = false

  function allocWords(words: string[], committed: boolean, reuseFrom?: LiveDictationWord[]): LiveDictationWord[] {
    return words.map((text, idx) => {
      const prev = reuseFrom?.[idx]
      if (prev && prev.text === text) {
        return { id: prev.id, text, committed }
      }
      return { id: nextWordId++, text, committed }
    })
  }

  function resetLiveState(): void {
    committedWords.value = []
    partialWords.value = []
    pcmChunks = []
    pcmSampleCount = 0
    speechDetectedInWindow = false
    lastSpeechAt = 0
    inFlightChunk = false
    audioLevel.value = 0
    elapsedSeconds.value = 0
  }

  function teardownAudio(): void {
    if (elapsedTimer) {
      clearInterval(elapsedTimer)
      elapsedTimer = null
    }
    if (streamTimer) {
      clearInterval(streamTimer)
      streamTimer = null
    }
    if (processorNode) {
      processorNode.disconnect()
      processorNode.onaudioprocess = null
      processorNode = null
    }
    if (sourceNode) {
      sourceNode.disconnect()
      sourceNode = null
    }
    if (audioCtx) {
      void audioCtx.close().catch(() => {})
      audioCtx = null
    }
    if (stream) {
      for (const track of stream.getTracks()) {
        track.stop()
      }
      stream = null
    }
    audioLevel.value = 0
  }

  async function transcribeWindow(samples: Float32Array): Promise<string> {
    const wav = encodeWavPcm16(samples, TARGET_SAMPLE_RATE)
    const audioBase64 = uint8ArrayToBase64(wav)
    const res = await transcribeAudio({ audioBase64 })
    return res.text.trim()
  }

  function commitCurrentPartial(): void {
    if (partialWords.value.length > 0) {
      committedWords.value = [
        ...committedWords.value,
        ...partialWords.value.map((w) => ({ ...w, committed: true })),
      ]
      partialWords.value = []
    }
    pcmChunks = []
    pcmSampleCount = 0
    speechDetectedInWindow = false
  }

  async function pollLiveChunk(): Promise<void> {
    if (
      state.value !== 'recording' ||
      !livePreviewEnabled ||
      inFlightChunk ||
      !speechDetectedInWindow ||
      pcmSampleCount < MIN_CHUNK_SAMPLES
    ) {
      return
    }

    inFlightChunk = true
    const snapshot = mergeFloatChunks(pcmChunks)
    const now = Date.now()
    const shouldCommit =
      pcmSampleCount >= MAX_WINDOW_SAMPLES ||
      (lastSpeechAt > 0 && now - lastSpeechAt >= PAUSE_COMMIT_MS)

    try {
      const text = await transcribeWindow(snapshot)
      if (sessionCancelled || state.value !== 'recording') return
      const tokens = splitWords(text)
      if (tokens.length > 0) {
        partialWords.value = allocWords(tokens, false, partialWords.value)
      }
      if (shouldCommit) {
        commitCurrentPartial()
      }
    } catch {
      // Erros transitórios de chunk não interrompem a gravação; a passada final trata.
    } finally {
      inFlightChunk = false
    }
  }

  async function start(): Promise<boolean> {
    if (state.value !== 'idle') return false
    error.value = null
    needsSetup.value = false
    sessionCancelled = false
    resetLiveState()

    let status: WhisperStatus
    try {
      status = await getWhisperStatus()
    } catch (err) {
      error.value = err instanceof Error ? err.message : String(err)
      return false
    }

    if (!status.ready) {
      needsSetup.value = true
      return false
    }
    livePreviewEnabled = status.livePreview

    if (!navigator.mediaDevices?.getUserMedia) {
      error.value = t('transcription.errors.noMicrophone')
      return false
    }

    try {
      stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          channelCount: 1,
          echoCancellation: true,
          noiseSuppression: true,
          autoGainControl: true,
        },
      })
    } catch (err) {
      const name = err instanceof DOMException ? err.name : ''
      if (name === 'NotAllowedError' || name === 'PermissionDeniedError') {
        error.value = t('transcription.errors.permissionDenied')
      } else if (name === 'NotFoundError' || name === 'DevicesNotFoundError') {
        error.value = t('transcription.errors.noMicrophone')
      } else {
        error.value = err instanceof Error ? err.message : t('transcription.errors.captureFailed')
      }
      return false
    }

    try {
      audioCtx = new AudioContext()
      if (audioCtx.state === 'suspended') {
        await audioCtx.resume()
      }
      sourceNode = audioCtx.createMediaStreamSource(stream)
      processorNode = audioCtx.createScriptProcessor(SCRIPT_BUFFER_SIZE, 1, 1)
      const inputRate = audioCtx.sampleRate

      processorNode.onaudioprocess = (event) => {
        if (state.value !== 'recording') return
        const input = event.inputBuffer.getChannelData(0)
        const rms = computeRms(input)
        audioLevel.value = Math.min(1, rms * 10)
        if (rms >= SPEECH_RMS_THRESHOLD) {
          speechDetectedInWindow = true
          lastSpeechAt = Date.now()
        }
        const downsampled = downsampleTo16k(input, inputRate)
        pcmChunks.push(downsampled)
        pcmSampleCount += downsampled.length
      }

      sourceNode.connect(processorNode)
      processorNode.connect(audioCtx.destination)

      state.value = 'recording'
      const startedAt = Date.now()
      elapsedTimer = setInterval(() => {
        elapsedSeconds.value = Math.floor((Date.now() - startedAt) / 1000)
      }, 250)

      if (livePreviewEnabled) {
        streamTimer = setInterval(() => {
          void pollLiveChunk()
        }, STREAM_INTERVAL_MS)
      }
      return true
    } catch (err) {
      teardownAudio()
      error.value = err instanceof Error ? err.message : t('transcription.errors.captureFailed')
      return false
    }
  }

  async function stop(): Promise<string> {
    if (state.value !== 'recording') return ''

    const remainingSamples =
      pcmSampleCount >= MIN_FINAL_SAMPLES ? mergeFloatChunks(pcmChunks) : null

    teardownAudio()
    state.value = 'transcribing'

    try {
      if (remainingSamples) {
        const finalChunkText = await transcribeWindow(remainingSamples)
        const tokens = splitWords(finalChunkText)
        if (tokens.length > 0) {
          partialWords.value = allocWords(tokens, true, partialWords.value)
        }
      }
      commitCurrentPartial()
      return committedWords.value.map((w) => w.text).join(' ').trim()
    } catch (err) {
      error.value = err instanceof Error ? err.message : t('transcription.errors.transcribeFailed')
      return committedWords.value.map((w) => w.text).join(' ').trim()
    } finally {
      state.value = 'idle'
      resetLiveState()
    }
  }

  function cancel(): void {
    sessionCancelled = true
    teardownAudio()
    state.value = 'idle'
    resetLiveState()
  }

  onUnmounted(() => {
    sessionCancelled = true
    teardownAudio()
  })

  return {
    state,
    elapsedSeconds,
    audioLevel,
    error,
    needsSetup,
    liveWords,
    liveText,
    start,
    stop,
    cancel,
  }
}
