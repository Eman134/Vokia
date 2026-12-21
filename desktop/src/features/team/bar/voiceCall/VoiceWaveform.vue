<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'

const props = defineProps<{ level: number }>()

const BAR_COUNT = 24
const SAMPLE_MS = 80
const CALM_SAMPLE_MS = 500
const MIN_HEIGHT_PERCENT = 12
const REDUCED_MOTION_QUERY = '(prefers-reduced-motion: reduce)'

const levels = ref<number[]>(Array.from({ length: BAR_COUNT }, () => 0))
let timer: ReturnType<typeof setInterval> | undefined

onMounted(() => {
  const calm = window.matchMedia(REDUCED_MOTION_QUERY).matches
  // Com movimento reduzido as barras viram um medidor de volume, sem rolagem.
  timer = setInterval(
    () => {
      levels.value = calm ? levels.value.map(() => props.level) : [...levels.value.slice(1), props.level]
    },
    calm ? CALM_SAMPLE_MS : SAMPLE_MS,
  )
})
onUnmounted(() => clearInterval(timer))
</script>

<template>
  <div class="flex h-5 shrink-0 items-center gap-px" aria-hidden="true" data-testid="voice-call-waveform">
    <span
      v-for="(value, index) in levels"
      :key="index"
      class="w-0.5 rounded-full bg-accent"
      :style="{ height: `${Math.max(MIN_HEIGHT_PERCENT, value * 100)}%` }"
    />
  </div>
</template>
