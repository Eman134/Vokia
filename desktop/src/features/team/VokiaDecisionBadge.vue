<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { DEFAULT_JITTER, sketchEllipse } from '../../ui/sketch/sketchPath'
import VokiaDecisionMascot from './bar/VokiaDecisionMascot.vue'
import { usePromptDecision } from './usePromptDecision'

const { t } = useI18n()

const props = defineProps<{
  text: string
}>()

const { thinking, result } = usePromptDecision(() => props.text)

const RING_BOX = 32
const RING_CENTER = RING_BOX / 2
const RING_RADIUS = 13
const RING_STROKE = 2.5
const RING_OFFSET = RING_CENTER - RING_RADIUS
const RING_SEED = 5
const RING_PATH = sketchEllipse(RING_RADIUS * 2, RING_RADIUS * 2, RING_SEED, DEFAULT_JITTER)
const PATH_LENGTH = 100
const SEGMENT_COUNT = 4
const SEGMENT_ARC = 20
const SEGMENT_GAP = 5
const SEGMENT_STEP = SEGMENT_ARC + SEGMENT_GAP
const SEGMENT_TRACK_DASH = `${SEGMENT_ARC} ${SEGMENT_GAP}`
const SEGMENT_SINGLE_DASH = `${SEGMENT_ARC} ${PATH_LENGTH - SEGMENT_ARC}`
const SEGMENT_OFFSETS = Array.from({ length: SEGMENT_COUNT }, (_, i) => -i * SEGMENT_STEP)

const clampedScore = computed(() => {
  if (!result.value) return 0
  return Math.max(0, Math.min(SEGMENT_COUNT, Math.round(result.value.score)))
})

const activeSegmentStrokeClass = computed(() => {
  if (clampedScore.value >= 3) return 'stroke-emerald-500 dark:stroke-emerald-400'
  if (clampedScore.value === 2) return 'stroke-amber-500 dark:stroke-amber-400'
  return 'stroke-rose-500 dark:stroke-rose-400'
})

const ringTitle = computed(() => {
  if (!result.value) return 'Vokia Decision'
  const hint = result.value.suggestions[0] || t('team.decisionBadge.clearPrompt')
  return `Vokia Decision · ${clampedScore.value}/${SEGMENT_COUNT} · ${hint}`
})
</script>

<template>
  <div
    v-if="thinking || result"
    class="flex items-center gap-2 px-1 text-xs text-muted transition-opacity"
  >
    <span
      class="relative inline-flex size-7.5 shrink-0 items-center justify-center"
      :title="ringTitle"
      data-testid="conversation-decision-ring"
    >
      <svg
        class="size-full shrink-0"
        :class="{ 'animate-pulse': thinking }"
        :viewBox="`0 0 ${RING_BOX} ${RING_BOX}`"
        fill="none"
        :stroke-width="RING_STROKE"
        aria-hidden="true"
      >
        <g :transform="`translate(${RING_OFFSET} ${RING_OFFSET})`">
          <path
            :d="RING_PATH"
            class="stroke-line"
            :pathLength="PATH_LENGTH"
            stroke-linecap="round"
            :stroke-dasharray="SEGMENT_TRACK_DASH"
          />
          <path
            v-for="(offset, index) in SEGMENT_OFFSETS"
            v-show="result && index < clampedScore"
            :key="index"
            :d="RING_PATH"
            :class="activeSegmentStrokeClass"
            class="transition-colors duration-200"
            :pathLength="PATH_LENGTH"
            stroke-linecap="round"
            :stroke-dasharray="SEGMENT_SINGLE_DASH"
            :stroke-dashoffset="offset"
          />
        </g>
      </svg>
      <span class="pointer-events-none absolute inset-0 flex items-center justify-center">
        <VokiaDecisionMascot :score="clampedScore" :thinking="thinking" :size="18" />
      </span>
    </span>
    <div
      v-if="thinking"
      class="rounded-full bg-surface-2 px-2.5 py-0.5 text-[11px] text-muted"
    >
      {{ t('team.decisionBadge.thinking') }}
    </div>
    <div
      v-else-if="result"
      class="flex min-w-0 items-center gap-2 rounded-full bg-surface-2 px-2.5 py-0.5 text-[11px]"
    >
      <span
        class="font-medium"
        :class="
          result.score >= 3
            ? 'text-emerald-600 dark:text-emerald-400'
            : result.score === 2
              ? 'text-amber-600 dark:text-amber-400'
              : 'text-rose-600 dark:text-rose-400'
        "
      >
        {{ result.score }}/{{ result.maxScore }}
      </span>
      <span v-if="result.suggestions.length > 0" class="truncate text-muted">
        {{ result.suggestions[0] }}
      </span>
      <span v-else class="text-emerald-600/80 dark:text-emerald-400/80">
        {{ t('team.decisionBadge.clearPrompt') }}
      </span>
    </div>
  </div>
</template>
