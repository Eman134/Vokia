import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { prototypeCallRequest } from '../../../prototype/prototypeAgentRequest'
import { ensurePrototypeThread } from '../../../prototype/prototypeThread'
import { usePrototypeEditor } from '../../../prototype/usePrototypeEditor'
import { useProjects } from '../../../projects/useProjects'
import { useVoiceRecorder } from '../../../transcription/useVoiceRecorder'
import { useFeed } from '../../useFeed'
import { useRequests, type RunResult } from '../../useRequests'
import { cleanSegment, INTENT_SILENCE_MS } from './callIntent'
import { useVoiceCallStore, type VoiceCallTarget } from './useVoiceCallStore'

const TICK_MS = 100
// Ruído contínuo nunca vira silêncio: passado este prazo o que já foi ouvido sai assim mesmo.
const MAX_HOLD_MS = 5_000

export function useVoiceCall(target: VoiceCallTarget) {
  const call = useVoiceCallStore()
  const requests = useRequests()
  const feed = useFeed()
  const editor = usePrototypeEditor()
  const projects = useProjects()

  const pending = ref<string[]>([])
  const inFlight = ref(false)
  // Envio recusado: o texto fica guardado até o usuário falar de novo, sem repetir sozinho em laço.
  const held = ref(false)
  const finishing = ref(false)
  let pendingSince = 0
  let ticker: ReturnType<typeof setInterval> | null = null
  let resolvedItemId: string | null | undefined = target.itemId

  const recorder = useVoiceRecorder({
    onSegment: (segment) => {
      if (call.muted) return
      const text = cleanSegment(segment)
      if (text === null) return
      if (pending.value.length === 0) pendingSince = Date.now()
      pending.value.push(text)
      held.value = false
      sendWhenReady()
    },
  })

  function toggleMute(): void {
    const next = !call.muted
    call.setMuted(next)
    recorder.setMuted(next)
    if (next) {
      pending.value = []
      held.value = false
    }
  }

  const heard = computed(() => {
    const partial = recorder.liveWords.value.filter((word) => !word.committed).map((word) => word.text)
    return [...pending.value, ...partial].join(' ')
  })

  function keep(speech: string): void {
    pending.value.unshift(speech)
    held.value = true
  }

  async function send(): Promise<void> {
    const speech = pending.value.join(' ')
    pending.value = []
    inFlight.value = true
    const release = (): void => {
      inFlight.value = false
    }
    const refuse = (): void => {
      release()
      keep(speech)
    }
    try {
      if (resolvedItemId === undefined) {
        resolvedItemId = await ensurePrototypeThread({
          projectId: target.projectId,
          documentId: target.documentId,
          title: target.title,
          agent: target.agent,
        })
        if (resolvedItemId) {
          target.itemId = resolvedItemId
        }
      }
      const sent = await requests.send(prototypeCallRequest(target, call.intent, speech), target.agent, {
        projectId: target.projectId,
        channelId: resolvedItemId ? undefined : target.channelId,
        itemId: resolvedItemId ?? undefined,
        userAuthored: true,
        onRejected: refuse,
        onSettled: (result: RunResult) => {
          if (result === 'paused') refuse()
          else release()
        },
      })
      if (!sent) refuse()
    } catch (error) {
      refuse()
      feed.feed.push({ type: 'error', message: String(error) })
    }
  }

  function silenceElapsed(): boolean {
    const silence = INTENT_SILENCE_MS[call.intent]
    if (silence === 0 || Date.now() - pendingSince >= MAX_HOLD_MS) return true
    return !recorder.hasPendingSpeech() && Date.now() - recorder.lastSpeechAt() >= silence
  }

  function sendWhenReady(): void {
    if (finishing.value || call.muted || inFlight.value || held.value || pending.value.length === 0) return
    if (silenceElapsed()) void send()
  }

  function stopTicker(): void {
    if (ticker !== null) clearInterval(ticker)
    ticker = null
  }

  async function begin(): Promise<void> {
    if (await recorder.start()) {
      stopTicker()
      ticker = setInterval(sendWhenReady, TICK_MS)
    }
  }

  // O que ainda não saiu vai para a fila do agente, atrás do pedido em andamento.
  async function finish(): Promise<void> {
    if (finishing.value) return
    finishing.value = true
    stopTicker()
    if (recorder.state.value === 'recording') await recorder.stop()
    else recorder.cancel()
    if (pending.value.length > 0) await send()
    call.end()
  }

  watch(
    () => [editor.barTarget?.documentId, projects.selected?.id],
    ([documentId, projectId]) => {
      if (documentId !== target.documentId || projectId !== target.projectId) void finish()
    },
  )

  onMounted(() => void begin())
  onUnmounted(() => {
    stopTicker()
    call.end()
  })

  return { recorder, heard, held, inFlight, finishing, begin, finish, toggleMute }
}
