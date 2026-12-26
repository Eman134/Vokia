import { computed, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { holdWebviewAwake } from '../../shell/webviewRest'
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
import { PcmWindow } from './pcmWindow'
import { SignalWatch } from './signalWatch'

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

const STREAM_INTERVAL_MS = 650
const MIN_CHUNK_SAMPLES = TARGET_SAMPLE_RATE * 0.45 // 450 ms (evita disparos por cliques curtos)
const MAX_WINDOW_SAMPLES = TARGET_SAMPLE_RATE * 8 // 8 s para não cortar frases no meio
const PAUSE_COMMIT_MS = 700 // espera uma respiração curta antes de comitar a frase
const SPEECH_RMS_THRESHOLD = 0.0045
const MIN_FINAL_SAMPLES = Math.floor(TARGET_SAMPLE_RATE * 0.2)
const SCRIPT_BUFFER_SIZE = 4096

function splitWords(text: string): string[] {
  return text.trim().split(/\s+/).filter(Boolean)
}

export interface VoiceRecorderOptions {
  // Recebe cada trecho confirmado numa pausa; liga a segmentação mesmo sem prévia ao vivo.
  onSegment?: (text: string, spokenAt: number) => void
}

export function useVoiceRecorder(options: VoiceRecorderOptions = {}) {
  const { t } = useI18n()

  const state = ref<VoiceRecorderState>('idle')
  const elapsedSeconds = ref(0)
  const audioLevel = ref(0)
  const noSignal = ref(false)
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
  let isMuted = false
  let audioCtx: AudioContext | null = null
  let sourceNode: MediaStreamAudioSourceNode | null = null
  let processorNode: ScriptProcessorNode | null = null
  let elapsedTimer: ReturnType<typeof setInterval> | null = null
  let streamTimer: ReturnType<typeof setInterval> | null = null
  let releaseWebview: (() => void) | null = null

  const window16k = new PcmWindow()
  const signal = new SignalWatch()
  let inFlightChunk = false
  let activeFlush: Promise<void> | null = null
  let livePreviewEnabled = true
  // Identifica a gravação, renovada ao descarregar ou cancelar: a resposta de uma transcrição antiga não sobrescreve a atual.
  let session = 0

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
    window16k.clear()
    inFlightChunk = false
    audioLevel.value = 0
    elapsedSeconds.value = 0
  }

  function teardownAudio(): void {
    releaseWebview?.()
    releaseWebview = null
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
    noSignal.value = false
  }

  async function transcribeWindow(samples: Float32Array): Promise<string> {
    const wav = encodeWavPcm16(samples, TARGET_SAMPLE_RATE)
    const audioBase64 = uint8ArrayToBase64(wav)
    const res = await transcribeAudio({ audioBase64 })
    return res.text.trim()
  }

  function commitCurrentPartial(spokenAt: number): void {
    if (partialWords.value.length === 0) return
    const segment = partialWords.value.map((w) => w.text).join(' ')
    committedWords.value = [
      ...committedWords.value,
      ...partialWords.value.map((w) => ({ ...w, committed: true })),
    ]
    partialWords.value = []
    options.onSegment?.(segment, spokenAt)
  }

  async function pollLiveChunk(): Promise<void> {
    if (
      state.value !== 'recording' ||
      inFlightChunk ||
      !window16k.hasSpeech ||
      window16k.length < MIN_CHUNK_SAMPLES
    ) {
      return
    }

    const takenAt = Date.now()
    const shouldCommit =
      window16k.length >= MAX_WINDOW_SAMPLES || takenAt - window16k.lastSpeechAt >= PAUSE_COMMIT_MS
    if (!shouldCommit && !livePreviewEnabled) return

    inFlightChunk = true
    const spokenAt = window16k.speechStartedAt
    const snapshot = window16k.snapshot()
    const owner = session
    try {
      const text = await transcribeWindow(snapshot)
      if (owner !== session || state.value !== 'recording') return
      error.value = null
      const tokens = splitWords(text)
      if (tokens.length > 0) {
        partialWords.value = allocWords(tokens, false, partialWords.value)
      }
      if (shouldCommit) {
        window16k.drop(snapshot.length, takenAt)
        commitCurrentPartial(spokenAt)
      }
    } catch (err) {
      // Falha de um trecho não interrompe a gravação: o áudio fica na janela e a próxima passada tenta de novo.
      if (owner === session) error.value = err instanceof Error ? err.message : t('transcription.errors.transcribeFailed')
    } finally {
      if (owner === session) inFlightChunk = false
    }
  }

  async function start(): Promise<boolean> {
    if (state.value !== 'idle') return false
    error.value = null
    needsSetup.value = false
    const owner = ++session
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
          // Preferência, não exigência: com o microfone escolhido desligado, grava pelo padrão do sistema.
          deviceId: status.microphoneId ? { ideal: status.microphoneId } : undefined,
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

    // Cancelado enquanto o sistema pedia o microfone: solta a captura que acabou de chegar.
    if (owner !== session) {
      teardownAudio()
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
        if (isMuted) {
          audioLevel.value = 0
          return
        }
        const input = event.inputBuffer.getChannelData(0)
        const rms = computeRms(input)
        audioLevel.value = Math.min(1, rms * 10)
        signal.observe(rms, Date.now())
        window16k.append(downsampleTo16k(input, inputRate), rms >= SPEECH_RMS_THRESHOLD, Date.now())
      }

      sourceNode.connect(processorNode)
      processorNode.connect(audioCtx.destination)

      state.value = 'recording'
      releaseWebview = holdWebviewAwake()
      const startedAt = Date.now()
      signal.restart(startedAt)
      elapsedTimer = setInterval(() => {
        const now = Date.now()
        elapsedSeconds.value = Math.floor((now - startedAt) / 1000)
        noSignal.value = !isMuted && signal.isSilent(now)
      }, 250)

      if (livePreviewEnabled || options.onSegment) {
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
    if (activeFlush) await activeFlush
    if (state.value !== 'recording') return ''

    const spokenAt = window16k.speechStartedAt
    // Só silêncio não vai ao Whisper, que inventa frases nele.
    const remainingSamples =
      window16k.hasSpeech && window16k.length >= MIN_FINAL_SAMPLES ? window16k.snapshot() : null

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
      commitCurrentPartial(spokenAt)
      return committedWords.value.map((w) => w.text).join(' ').trim()
    } catch (err) {
      error.value = err instanceof Error ? err.message : t('transcription.errors.transcribeFailed')
      return committedWords.value.map((w) => w.text).join(' ').trim()
    } finally {
      state.value = 'idle'
      resetLiveState()
    }
  }

  function setMuted(muted: boolean): void {
    isMuted = muted
    signal.restart(Date.now())
    noSignal.value = false
    if (stream) {
      for (const track of stream.getAudioTracks()) {
        track.enabled = !muted
      }
    }
    if (muted) {
      audioLevel.value = 0
    }
  }

  // Finaliza e transcreve o áudio já capturado antes de mutar, sem descartar o que o usuário acabou de falar.
  async function flush(): Promise<void> {
    if (state.value !== 'recording') return
    if (activeFlush) return activeFlush
    const run = (async () => {
      const spokenAt = window16k.speechStartedAt
      const remainingSamples =
        window16k.hasSpeech && window16k.length >= MIN_FINAL_SAMPLES
          ? window16k.snapshot()
          : null
      session++
      inFlightChunk = false
      window16k.clear()
      if (!remainingSamples) {
        commitCurrentPartial(spokenAt)
        return
      }
      const owner = session
      inFlightChunk = true
      try {
        const finalChunkText = await transcribeWindow(remainingSamples)
        if (owner !== session || state.value !== 'recording') return
        const tokens = splitWords(finalChunkText)
        if (tokens.length > 0) {
          partialWords.value = allocWords(tokens, true, partialWords.value)
        }
        commitCurrentPartial(spokenAt)
      } catch (err) {
        if (owner === session) {
          error.value = err instanceof Error ? err.message : t('transcription.errors.transcribeFailed')
        }
      } finally {
        if (owner === session) inFlightChunk = false
      }
    })()
    activeFlush = run
    try {
      await run
    } finally {
      if (activeFlush === run) activeFlush = null
    }
  }

  function cancel(): void {
    session++
    isMuted = false
    teardownAudio()
    state.value = 'idle'
    resetLiveState()
  }

  onUnmounted(() => {
    session++
    teardownAudio()
  })

  return {
    state,
    elapsedSeconds,
    audioLevel,
    noSignal,
    error,
    needsSetup,
    liveWords,
    liveText,
    hasPendingSpeech: () => !isMuted && window16k.hasSpeech,
    lastSpeechAt: () => window16k.lastSpeechAt,
    setMuted,
    flush,
    start,
    stop,
    cancel,
  }
}
