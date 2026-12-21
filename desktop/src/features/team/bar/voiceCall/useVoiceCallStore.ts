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
}

export const useVoiceCallStore = defineStore('voiceCall', () => {
  const target = shallowRef<VoiceCallTarget | null>(null)
  const intent = ref<CallIntent>('balanced')

  function start(next: VoiceCallTarget): void {
    target.value ??= next
  }

  function end(): void {
    target.value = null
  }

  return { target, intent, start, end }
})
