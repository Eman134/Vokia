<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { TurnUsage } from '../events'
import { formatTokenCount, turnTokens } from '../messageUsageFormat'

const props = defineProps<{ usage?: TurnUsage | null; agent: string }>()
const { t } = useI18n()

const notices = computed(() => {
  const usage = props.usage
  if (!usage) return []
  const lines: { key: string; text: string }[] = []
  if (usage.compactedFrom != null) {
    const before = formatTokenCount(usage.compactedFrom)
    lines.push({ key: 'compacted', text: t('team.usage.compacted', { agent: props.agent, before }) })
  }
  if (usage.overLimit != null) {
    const fields = { total: formatTokenCount(turnTokens(usage)), limit: formatTokenCount(usage.overLimit) }
    const text = usage.apiCalls
      ? t('team.usage.overLimitCalls', { ...fields, calls: usage.apiCalls })
      : t('team.usage.overLimit', fields)
    lines.push({ key: 'over-limit', text })
  }
  return lines
})
</script>

<template>
  <p v-for="notice in notices" :key="notice.key" class="text-small text-muted" :data-testid="`turn-usage-${notice.key}`">
    {{ notice.text }}
  </p>
</template>
