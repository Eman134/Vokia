<script setup lang="ts">
import ProviderAvatar from '../../providers/ProviderAvatar.vue'
import AgentPortrait from '../../team/AgentPortrait.vue'

const AVATAR_SIZE = 28
const LIVE_DOT_CLASSES = 'absolute -right-0.5 -bottom-0.5 size-2 rounded-full bg-accent motion-reduce:animate-none animate-pulse'

// `providerId` só vem quando quem responde é o próprio modelo, sem agente: aí o rosto é o logo do provedor.
defineProps<{ agentId: string; providerId: string | null; live?: boolean }>()
</script>

<template>
  <span class="relative mt-0.5 flex shrink-0" aria-hidden="true">
    <ProviderAvatar v-if="providerId" :provider-id="providerId" :size="AVATAR_SIZE" data-testid="ephemeral-provider-avatar" />
    <AgentPortrait v-else :who="agentId" :size="AVATAR_SIZE" :emotion="live ? 'pensando' : undefined" :animated="live" />
    <span v-if="live" :class="LIVE_DOT_CLASSES" />
  </span>
</template>
