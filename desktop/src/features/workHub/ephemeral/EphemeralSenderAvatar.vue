<script setup lang="ts">
import ProviderIcon from '../../providers/ProviderIcon.vue'
import AgentPortrait from '../../team/AgentPortrait.vue'

const LIVE_DOT_CLASSES = 'absolute -right-0.5 -bottom-0.5 size-2 rounded-full bg-accent motion-reduce:animate-none animate-pulse'

// `providerId` só vem quando quem responde é o próprio modelo, sem agente: aí o rosto é o logo do provedor.
defineProps<{ agentId: string; providerId: string | null; live?: boolean }>()
</script>

<template>
  <span class="relative mt-0.5 flex shrink-0" aria-hidden="true">
    <span v-if="providerId" class="inline-flex size-7 items-center justify-center rounded-full border border-line bg-surface" data-testid="ephemeral-provider-avatar">
      <ProviderIcon :provider-id="providerId" :size="16" />
    </span>
    <AgentPortrait v-else :who="agentId" :size="28" :emotion="live ? 'pensando' : undefined" :animated="live" />
    <span v-if="live" :class="LIVE_DOT_CLASSES" />
  </span>
</template>
