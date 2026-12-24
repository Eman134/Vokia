import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { t } from '../../../../i18n'
import { prototypeCallRequest } from '../../../prototype/prototypeAgentRequest'
import { ensurePrototypeThread } from '../../../prototype/prototypeThread'
import { usePrototypeEditor } from '../../../prototype/usePrototypeEditor'
import { useProjects } from '../../../projects/useProjects'
import { useVoiceRecorder } from '../../../transcription/useVoiceRecorder'
import { useDecisions } from '../../../decisions/useDecisions'
import { useFeed } from '../../useFeed'
import { useRequests, type RunResult } from '../../useRequests'
import { cleanSegment, INTENT_SILENCE_MS, mergeVoiceSegments } from './callIntent'
import { useCallInbox } from './useCallInbox'
import { useVoiceCallStore, type VoiceCallTarget } from './useVoiceCallStore'

const TICK_MS = 100
// Ruído contínuo nunca vira silêncio: passado este prazo o que já foi ouvido sai assim mesmo.
const MAX_HOLD_MS = 5_000

interface HeardSegment {
  text: string
  // Início da fala: decide se ela veio depois da pergunta.
  spokenAt: number
  // Chegada da transcrição: conta a espera antes do envio.
  heardAt: number
}

function joinSegments(segments: readonly HeardSegment[]): string {
  return mergeVoiceSegments(segments.map((segment) => segment.text))
}

export function useVoiceCall(target: VoiceCallTarget) {
  const call = useVoiceCallStore()
  const requests = useRequests()
  const feed = useFeed()
  const editor = usePrototypeEditor()
  const projects = useProjects()
  const decisions = useDecisions()
  const inbox = useCallInbox()

  const pending = ref<HeardSegment[]>([])
  const inFlight = ref(false)
  // Envio recusado: o texto fica guardado até o usuário falar de novo, sem repetir sozinho em laço.
  const held = ref(false)
  const finishing = ref(false)
  let ticker: ReturnType<typeof setInterval> | null = null
  let resolvedItemId: string | null | undefined = target.itemId

  const recorder = useVoiceRecorder({
    onSegment: (segment, spokenAt) => {
      const text = cleanSegment(segment)
      if (text === null) return
      pending.value.push({ text, spokenAt, heardAt: Date.now() })
      held.value = false
      sendWhenReady()
    },
  })

  async function toggleMute(): Promise<void> {
    const next = !call.muted
    call.setMuted(next)
    recorder.setMuted(next)
    if (next) {
      // Ao mutar logo após falar, finaliza o trecho capturado e envia imediatamente o que ficou pendente.
      await recorder.flush()
      sendWhenReady()
    }
  }

  const heard = computed(() => {
    const partial = recorder.liveWords.value.filter((word) => !word.committed).map((word) => word.text)
    return [joinSegments(pending.value), ...partial].filter(Boolean).join(' ')
  })

  function keep(speech: string): void {
    // Pedido recusado nunca vira resposta de uma pergunta feita depois.
    pending.value.unshift({ text: speech, spokenAt: 0, heardAt: 0 })
    held.value = true
  }

  async function send(): Promise<void> {
    const speech = joinSegments(pending.value)
    pending.value = []
    await deliver(speech)
  }

  async function deliver(speech: string): Promise<void> {
    call.dismissReply()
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
      const sent = await requests.send(
        prototypeCallRequest(
          {
            documentId: target.documentId,
            title: target.title,
            elements: editor.selectedElements,
          },
          call.intent,
          speech,
        ),
        target.agent,
        {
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

  // Só o que foi dito depois da pergunta a responde; o que veio antes continua sendo um pedido.
  function answerSegments(): HeardSegment[] {
    const askedAt = inbox.askedAt.value
    return askedAt === null ? [] : pending.value.filter((segment) => segment.spokenAt >= askedAt)
  }

  function answerPending(segments: readonly HeardSegment[]): void {
    pending.value = pending.value.filter((segment) => !segments.includes(segment))
    inbox.answer(joinSegments(segments))
  }

  function silenceElapsed(since: number): boolean {
    const silence = INTENT_SILENCE_MS[call.intent]
    if (silence === 0 || Date.now() - since >= MAX_HOLD_MS) return true
    return !recorder.hasPendingSpeech() && Date.now() - recorder.lastSpeechAt() >= silence
  }

  function sendWhenReady(): void {
    if (finishing.value || held.value) return
    const answers = answerSegments()
    if (answers[0]) {
      if (call.muted || silenceElapsed(answers[0].heardAt)) answerPending(answers)
      return
    }
    const [first] = pending.value
    if (first && !inFlight.value && !inbox.holdsRequests.value && (call.muted || silenceElapsed(first.heardAt))) void send()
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
    const answers = answerSegments()
    if (answers.length > 0) answerPending(answers)
    if (inbox.holdsRequests.value && pending.value.length > 0) {
      feed.notify(t('voiceCall.unsentOnEnd', { speech: joinSegments(pending.value) }))
    } else if (pending.value.length > 0) {
      await send()
    }
    call.end()
  }

  watch(
    () => [editor.barTarget?.documentId, projects.selected?.id],
    ([documentId, projectId]) => {
      if (documentId !== target.documentId || projectId !== target.projectId) void finish()
    },
  )

  watch(
    () => call.typedRequest,
    (request) => {
      if (request) void deliver(request.text)
    },
  )
  watch(inbox.unsentIds, (ids) => ids.forEach((id) => decisions.flush(id)))

  onMounted(() => {
    decisions.setOpen(false)
    void call.loadIntent()
    void begin()
  })
  onUnmounted(() => {
    stopTicker()
    call.end()
  })

  return { recorder, inbox, heard, held, inFlight, finishing, begin, finish, toggleMute }
}
