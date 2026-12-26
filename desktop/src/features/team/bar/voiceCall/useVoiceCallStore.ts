import { ref, shallowReactive, shallowRef } from 'vue'
import { defineStore } from 'pinia'
import { getWhisperStatus, updateWhisperConfig } from '../../../transcription/transcriptionApi'
import type { CallIntent } from './callIntent'
import type { VoiceCallTarget } from './voiceCallTarget'

export interface CallText {
  text: string
}

export const useVoiceCallStore = defineStore('voiceCall', () => {
  const target = shallowRef<VoiceCallTarget | null>(null)
  const intent = ref<CallIntent>('balanced')
  const muted = ref(false)
  // Falta de som no microfone: o aviso mora na coluna acima da barra, longe dos controles.
  const noSignal = ref(false)
  // Um objeto novo a cada envio: repetir o mesmo texto também precisa ser percebido por quem observa.
  const spokenAnswer = shallowRef<CallText | null>(null)
  const typedRequest = shallowRef<CallText | null>(null)
  // Só respostas depois deste instante aparecem no cartão da chamada.
  const repliesAfter = ref(0)
  // Barras mostrando os controles da chamada agora.
  const visibleIslands = ref(0)

  function start(next: VoiceCallTarget): void {
    if (!target.value) {
      // Reativo por dentro: a thread do protótipo só entra no destino no primeiro pedido.
      target.value = shallowReactive(next)
      muted.value = false
      spokenAnswer.value = null
      typedRequest.value = null
      dismissReply()
    }
  }

  async function loadIntent(): Promise<void> {
    try {
      intent.value = (await getWhisperStatus()).callIntent
    } catch (error) {
      console.warn('[voiceCall] falha ao ler o modo salvo:', error)
    }
  }

  // O modo trocado na chamada fica salvo e aparece igual nas configurações.
  async function chooseIntent(next: CallIntent): Promise<void> {
    intent.value = next
    try {
      await updateWhisperConfig({ callIntent: next })
    } catch (error) {
      console.warn('[voiceCall] falha ao salvar o modo:', error)
    }
  }

  function setMuted(next: boolean): void {
    muted.value = next
  }

  function dismissReply(): void {
    repliesAfter.value = Date.now()
  }

  function end(): void {
    target.value = null
    muted.value = false
    noSignal.value = false
  }

  return { target, intent, muted, noSignal, spokenAnswer, typedRequest, repliesAfter, visibleIslands, start, loadIntent, chooseIntent, setMuted, dismissReply, end }
})
