import { ref, shallowRef } from 'vue'
import { defineStore } from 'pinia'
import type { Agent } from '../../events'
import type { CallIntent } from './callIntent'

// Fixado ao iniciar: navegar ou citar outro projeto em voz alta não muda o destino dos pedidos.
export interface VoiceCallTarget {
  agent: Agent
  documentId: string
  title: string
  projectId: number
  channelId: number
  itemId?: string | null
}

export const useVoiceCallStore = defineStore('voiceCall', () => {
  const target = shallowRef<VoiceCallTarget | null>(null)
  const intent = ref<CallIntent>('balanced')
  const muted = ref(false)

  function start(next: VoiceCallTarget): void {
    if (!target.value) {
      target.value = next
      muted.value = false
    }
  }

  function setMuted(next: boolean): void {
    muted.value = next
  }

  function toggleMute(): void {
    muted.value = !muted.value
  }

  function end(): void {
    target.value = null
    muted.value = false
  }

  return { target, intent, muted, start, setMuted, toggleMute, end }
})
