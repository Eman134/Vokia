<script setup lang="ts">
import { toRef } from 'vue'
import type { VokiaMessage } from '../events'
import TokenUsageChart from '../TokenUsageChart.vue'
import EconomyModeIcon from './EconomyModeIcon.vue'
import { useMessageMeta } from './useMessageMeta'

const props = defineProps<{ message: VokiaMessage }>()

const USAGE_REVEAL_CLASSES =
  'flex items-center gap-2 opacity-0 transition-opacity duration-150 group-hover:opacity-100 focus-within:opacity-100 motion-reduce:transition-none'

const meta = useMessageMeta(toRef(props, 'message'))
</script>

<template>
  <time class="text-small tabular-nums text-muted">{{ meta.timeFormat.value.format(message.time) }}</time>
  <span v-if="meta.usageModel.value" data-testid="message-usage" class="inline-flex items-center gap-1 text-small text-muted">
    <span>· {{ meta.usageModel.value }}</span>
    <EconomyModeIcon :active="message.usage?.economyMode" />
  </span>
  <span v-if="meta.usageCost.value || meta.usageSplit.value" data-testid="message-usage-detail" :class="USAGE_REVEAL_CLASSES">
    <span v-if="meta.usageCost.value" class="tabular-nums text-small text-muted">· {{ meta.usageCost.value }}</span>
    <TokenUsageChart :usage="message.usage" />
  </span>
</template>
