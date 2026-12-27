<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Phone } from 'lucide-vue-next'
import UiLabelDivider from '../../../ui/UiLabelDivider.vue'
import { agentName } from '../agents'

defineProps<{ agent: string }>()

const { t } = useI18n()
</script>

<template>
  <UiLabelDivider class="mb-3 text-caption text-muted" data-testid="voice-call-divider">
    <Phone class="size-3.5 shrink-0" aria-hidden="true" />
    <span class="truncate">{{ t('voiceCall.message.started', { agent: agentName(agent) }) }}</span>
  </UiLabelDivider>
</template>
