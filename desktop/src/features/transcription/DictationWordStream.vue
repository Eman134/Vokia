<script setup lang="ts">
import type { LiveDictationWord } from './useVoiceRecorder'

defineProps<{
  words: LiveDictationWord[]
  inline?: boolean
}>()
</script>

<template>
  <span
    :class="inline ? 'inline' : 'inline-flex flex-wrap items-baseline gap-x-1'"
    data-testid="dictation-word-stream"
  >
    <template v-for="(word, index) in words" :key="word.id">
      <span
        class="vokia-dictation-word inline-block"
        :class="word.committed ? 'text-ink' : 'text-muted'"
      >{{ word.text }}</span><template v-if="inline && index < words.length - 1">{{ ' ' }}</template>
    </template>
  </span>
</template>

<style scoped>
@keyframes vokia-word-reveal {
  from {
    opacity: 0;
    transform: translateY(3px);
    filter: blur(2px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
    filter: blur(0);
  }
}

.vokia-dictation-word {
  animation: vokia-word-reveal 180ms cubic-bezier(0.22, 1, 0.36, 1) both;
}

@media (prefers-reduced-motion: reduce) {
  .vokia-dictation-word {
    animation: none;
  }
}
</style>
