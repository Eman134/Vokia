<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import VokiaDecisionRing from './bar/VokiaDecisionRing.vue'
import { usePromptDecision } from './usePromptDecision'

const { t } = useI18n()

const props = defineProps<{
  text: string
}>()

const { thinking, result } = usePromptDecision(() => props.text)

const SEGMENT_COUNT = 4

const clampedScore = computed(() => {
  if (!result.value) return 0
  return Math.max(0, Math.min(SEGMENT_COUNT, Math.round(result.value.score)))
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
    class="flex items-center gap-2 px-1 text-tiny text-muted transition-opacity duration-150 ease-out motion-reduce:transition-none"
  >
    <span
      class="relative inline-flex size-7.5 shrink-0 items-center justify-center"
      :title="ringTitle"
      data-testid="conversation-decision-ring"
    >
      <VokiaDecisionRing :score="clampedScore" :has-score="Boolean(result)" :thinking="thinking" />
    </span>
    <div
      v-if="thinking"
      class="rounded-sm border border-line bg-surface px-2 py-0.5 text-tiny text-muted shadow-seg"
    >
      {{ t('team.decisionBadge.thinking') }}
    </div>
    <div
      v-else-if="result"
      class="flex min-w-0 items-center gap-2 rounded-sm border border-line bg-surface px-2 py-0.5 text-tiny shadow-seg"
    >
      <span
        class="font-semibold tabular-nums"
        :class="
          result.score >= 3
            ? 'text-ok'
            : result.score === 2
              ? 'text-warn-text'
              : 'text-danger'
        "
      >
        {{ result.score }}/{{ result.maxScore }}
      </span>
      <span v-if="result.suggestions.length > 0" class="truncate text-muted">
        {{ result.suggestions[0] }}
      </span>
      <span v-else class="text-ok">
        {{ t('team.decisionBadge.clearPrompt') }}
      </span>
    </div>
  </div>
</template>
