<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Phone } from 'lucide-vue-next'
import { agentName } from '../agents'

defineProps<{ agent: string }>()

const { t } = useI18n()
</script>

<template>
  <div class="mb-3 flex items-center gap-3 text-caption text-muted" data-testid="voice-call-divider">
    <span class="h-px flex-1 bg-line" aria-hidden="true" />
    <span class="inline-flex min-w-0 items-center gap-1.5">
      <Phone class="size-3.5 shrink-0" aria-hidden="true" />
      <span class="truncate">{{ t('voiceCall.message.started', { agent: agentName(agent) }) }}</span>
    </span>
    <span class="h-px flex-1 bg-line" aria-hidden="true" />
  </div>
</template>
