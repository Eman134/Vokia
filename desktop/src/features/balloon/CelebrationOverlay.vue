<script setup lang="ts">
import { ref, watch } from 'vue'
import { useMoments } from './useMoments'

interface BalloonParticle {
  id: number
  left: number
  color: string
  delay: number
  duration: number
  scale: number
  drift: number
}

interface ConfettiParticle {
  id: number
  left: number
  color: string
  delay: number
  duration: number
  size: number
  spin: number
  drift: number
  round: boolean
}

const COLORS = [
  'var(--color-project-crimson)',
  'var(--color-feature-blue)',
  'var(--color-project-amber)',
  'var(--color-feature-green)',
  'var(--color-feature-purple)',
  'var(--color-project-rose)',
  'var(--color-project-cyan)',
] as const
const BALLOON_COUNT = 14
const CONFETTI_COUNT = 48
const CLEAR_AFTER_MS = 3900

const moments = useMoments()
const balloons = ref<BalloonParticle[]>([])
const confetti = ref<ConfettiParticle[]>([])
let seq = 0
let clearTimer: ReturnType<typeof setTimeout> | null = null

function spawnCelebration(): void {
  const nextBalloons: BalloonParticle[] = []
  for (let i = 0; i < BALLOON_COUNT; i += 1) {
    seq += 1
    nextBalloons.push({
      id: seq,
      left: 5 + ((i * 7 + Math.random() * 5) % 90),
      color: COLORS[i % COLORS.length]!,
      delay: Math.round(Math.random() * 550),
      duration: 2600 + Math.round(Math.random() * 900),
      scale: 0.85 + Math.random() * 0.35,
      drift: Math.round((Math.random() - 0.5) * 90),
    })
  }
  const nextConfetti: ConfettiParticle[] = []
  for (let i = 0; i < CONFETTI_COUNT; i += 1) {
    seq += 1
    nextConfetti.push({
      id: seq,
      left: 2 + Math.random() * 96,
      color: COLORS[i % COLORS.length]!,
      delay: Math.round(Math.random() * 450),
      duration: 2100 + Math.round(Math.random() * 1200),
      size: 6 + Math.round(Math.random() * 6),
      spin: 360 + Math.round(Math.random() * 540),
      drift: Math.round((Math.random() - 0.5) * 120),
      round: i % 4 === 0,
    })
  }
  balloons.value = nextBalloons
  confetti.value = nextConfetti

  if (clearTimer !== null) clearTimeout(clearTimer)
  clearTimer = setTimeout(() => {
    balloons.value = []
    confetti.value = []
    clearTimer = null
  }, CLEAR_AFTER_MS)
}

watch(
  () => moments.celebrationBurstId,
  (id) => {
    if (id > 0) spawnCelebration()
  },
)
</script>

<template>
  <Teleport to="body">
  <div
    v-if="balloons.length > 0 || confetti.length > 0"
    aria-hidden="true"
    class="pointer-events-none fixed inset-0 z-70 overflow-hidden"
  >
    <span
      v-for="piece in confetti"
      :key="`c-${piece.id}`"
      class="vokia-confetti fixed -top-6"
      :class="piece.round ? 'rounded-full' : 'rounded-[2px]'"
      :style="{
        left: `${piece.left}%`,
        width: `${piece.size}px`,
        height: `${piece.round ? piece.size : Math.round(piece.size * 0.6)}px`,
        backgroundColor: piece.color,
        '--delay': `${piece.delay}ms`,
        '--duration': `${piece.duration}ms`,
        '--drift': `${piece.drift}px`,
        '--spin': `${piece.spin}deg`,
      }"
    />

    <svg
      v-for="balloon in balloons"
      :key="`b-${balloon.id}`"
      viewBox="0 0 36 68"
      class="vokia-balloon fixed -bottom-24 h-17 w-9"
      :style="{
        left: `${balloon.left}%`,
        '--delay': `${balloon.delay}ms`,
        '--duration': `${balloon.duration}ms`,
        '--drift': `${balloon.drift}px`,
        '--scale': `${balloon.scale}`,
      }"
    >
      <path d="M18 40 Q15 52 19 66" fill="none" stroke="currentColor" stroke-width="1.2" class="text-muted/60" />
      <ellipse cx="18" cy="19" rx="14" ry="17" :fill="balloon.color" />
      <polygon points="15,36 21,36 18,40" :fill="balloon.color" />
      <ellipse cx="13" cy="12" rx="3.2" ry="5.5" fill="var(--color-accent-ink)" fill-opacity="0.35" transform="rotate(-20 13 12)" />
    </svg>
  </div>
  </Teleport>
</template>

<style scoped>
@keyframes vokia-balloon-rise {
  0% {
    opacity: 0;
    transform: translate3d(0, 0, 0) scale(var(--scale, 1));
  }
  12% {
    opacity: 1;
  }
  85% {
    opacity: 0.95;
  }
  100% {
    opacity: 0;
    transform: translate3d(var(--drift, 0px), -122vh, 0) scale(var(--scale, 1));
  }
}

@keyframes vokia-confetti-fall {
  0% {
    opacity: 0;
    transform: translate3d(0, 0, 0) rotate(0deg);
  }
  10% {
    opacity: 1;
  }
  88% {
    opacity: 1;
  }
  100% {
    opacity: 0;
    transform: translate3d(var(--drift, 0px), 112vh, 0) rotate(var(--spin, 540deg));
  }
}

.vokia-balloon {
  opacity: 0;
  animation: vokia-balloon-rise var(--duration, 3000ms) cubic-bezier(0.2, 0.75, 0.3, 1) var(--delay, 0ms) forwards;
}

.vokia-confetti {
  opacity: 0;
  animation: vokia-confetti-fall var(--duration, 2600ms) cubic-bezier(0.25, 0.46, 0.45, 0.94) var(--delay, 0ms) forwards;
}
</style>
