<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import AgentInstructions from '../AgentInstructions.vue'
import type { SubpanelProps } from './subpanelTypes'

defineProps<SubpanelProps>()
const { t } = useI18n()
</script>

<template>
  <div class="flex flex-col gap-3">
    <div class="rounded-md border border-line bg-surface-2 px-3 py-2 text-caption text-muted">
      {{ t('agents.subpanel.currentRole') }} <strong class="font-semibold text-ink">{{ agent.role }}</strong>
    </div>
    <AgentInstructions :key="agent.id" :agent="agent" />
  </div>
</template>
