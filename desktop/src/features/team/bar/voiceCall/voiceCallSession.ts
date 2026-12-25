import { shallowRef } from 'vue'
import type { useVoiceCall } from './useVoiceCall'

export type VoiceCallSession = ReturnType<typeof useVoiceCall>

// A gravação vive fora da barra: a ActionBar troca de instância ao entrar e sair da conversa, e a chamada continua.
export const voiceCallSession = shallowRef<VoiceCallSession | null>(null)
