<script setup lang="ts">
import { computed } from 'vue'
import type { VokiaMessage } from '../events'
import TemporaryOverrideBadge from '../../agents/TemporaryOverrideBadge.vue'
import { useTemporaryOverrides } from '../../providers/useTemporaryOverrides'

const props = defineProps<{ message: VokiaMessage }>()

const FALLBACK_REASON = 'usage-limit'

const overrides = useTemporaryOverrides()
const agent = computed(() => (props.message.from === 'user' ? null : props.message.from))
const override = computed(() => {
  const usage = props.message.usage
  const registered = agent.value ? overrides.byAgent(agent.value) : undefined
  return (
    registered ?? {
      cli: usage?.provider ?? '',
      model: usage?.model ?? '',
      originalCli: '',
      originalModel: '',
      reason: FALLBACK_REASON,
    }
  )
})
</script>

<template>
  <TemporaryOverrideBadge
    v-if="agent && message.usage?.isFallback"
    :override="override"
    :restoring="Boolean(overrides.restoring[agent])"
    @restore="overrides.restore(agent)"
  />
</template>
