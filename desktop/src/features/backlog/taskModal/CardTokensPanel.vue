<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { CardUsageSummary } from '../cardUsageApi'

defineProps<{ summary: CardUsageSummary }>()

const { t, locale } = useI18n()

function formatCount(value: number): string {
  return value.toLocaleString(locale.value)
}
</script>

<template>
  <div class="mt-2 flex flex-wrap items-center justify-between gap-2 border-t border-line/60 pt-2 text-tiny text-muted" data-testid="task-card-tokens">
    <span>{{ t('backlog.modal.tokensSummary') }}</span>
    <span class="font-mono text-ink tabular-nums">
      {{
        t('backlog.modal.tokensUsage', {
          input: formatCount(summary.inputTokens),
          output: formatCount(summary.outputTokens),
          turns: summary.turns,
        })
      }}
    </span>
  </div>
</template>
