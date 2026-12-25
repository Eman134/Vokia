<script setup lang="ts">
import { onUnmounted, watch } from 'vue'
import { useVoiceCall } from './useVoiceCall'
import { useVoiceCallStore } from './useVoiceCallStore'
import { voiceCallSession } from './voiceCallSession'
import type { VoiceCallTarget } from './voiceCallTarget'

const props = defineProps<{ target: VoiceCallTarget }>()

// Cobre a transição entre páginas, quando uma barra já saiu e a outra ainda não entrou.
const HIDDEN_BAR_GRACE_MS = 1500

const call = useVoiceCallStore()
const session = useVoiceCall(props.target)
voiceCallSession.value = session

// Sem barra na tela (oculta, offline, terminais em tela cheia) o microfone não pode seguir aberto sem controles à vista.
watch(
  () => call.visibleIslands === 0,
  (hidden, _previous, onCleanup) => {
    if (!hidden) return
    const timer = setTimeout(() => void session.finish(), HIDDEN_BAR_GRACE_MS)
    onCleanup(() => clearTimeout(timer))
  },
  { immediate: true },
)

onUnmounted(() => {
  if (voiceCallSession.value === session) voiceCallSession.value = null
})
</script>

<template>
  <slot />
</template>
