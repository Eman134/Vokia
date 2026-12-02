<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { usePromptDecision } from './usePromptDecision'

const { t } = useI18n()

const props = defineProps<{
  text: string
}>()

const { thinking, result } = usePromptDecision(() => props.text)
</script>

<template>
  <div
    v-if="thinking || result"
    class="flex items-center gap-2 px-1 text-xs text-muted transition-opacity"
  >
    <span
      class="inline-flex size-5 shrink-0 items-center justify-center rounded-full bg-accent/15 text-accent"
      :class="thinking ? 'animate-pulse' : ''"
      title="Vokia Decision"
    >
      🔥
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
        Vokia Decision · {{ result.score }}/{{ result.maxScore }}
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
