<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { TriangleAlert } from 'lucide-vue-next'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import { useRoster } from '../../team/useRoster'
import type { EphemeralRuntimeTurn } from './ephemeralApi'

const props = defineProps<{
  turn: EphemeralRuntimeTurn
  providerLabel: string
}>()

const emit = defineEmits<{
  resume: []
  discard: []
}>()

const { t } = useI18n()
const roster = useRoster()

const agentName = computed(
  () => props.turn.agentName || (props.turn.agentId && roster.nameOf(props.turn.agentId)) || props.providerLabel,
)
</script>

<template>
  <!-- O recuo alinha com o texto das mensagens, depois do avatar. -->
  <div role="status" data-testid="ephemeral-turn-interrupted" class="flex min-w-0 flex-col items-start gap-1.5 pl-9">
    <p class="flex min-w-0 items-center gap-1.5 text-caption font-medium text-danger">
      <UiIcon :icon="TriangleAlert" :size="14" class="shrink-0" />
      <span class="min-w-0">{{ t('workHub.interruptedBy', { name: agentName }) }}</span>
    </p>
    <div class="flex items-center gap-1.5">
      <UiButton variant="primary" size="sm" data-testid="ephemeral-resume-turn" @press="emit('resume')">
        {{ t('workHub.resumeTurn') }}
      </UiButton>
      <UiButton variant="quiet" size="sm" data-testid="ephemeral-discard-interrupted" @press="emit('discard')">
        {{ t('workHub.discard') }}
      </UiButton>
    </div>
  </div>
</template>
