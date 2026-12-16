<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import AvatarPicker from '../../identities/AvatarPicker.vue'
import { useRoster } from '../../team/useRoster'
import { BUILTIN_TEXT } from '../agentesCopy'
import type { AgentPatch, SubpanelProps } from './subpanelTypes'

const props = defineProps<SubpanelProps>()
const emit = defineEmits<{ patch: [changes: AgentPatch] }>()
const { t } = useI18n()
const roster = useRoster()
const labelId = useId()

// Retrato já usado por outro agente aparece indisponível, com o nome de quem o usa.
const owners = computed<Record<string, string>>(() =>
  Object.fromEntries(roster.agents.filter((agent) => agent.id !== props.agent.id).map((agent) => [agent.avatar, agent.name])),
)

const avatar = computed<string>({
  get: () => props.agent.avatar,
  set: (next) => {
    if (!props.agent.builtin && next !== props.agent.avatar) emit('patch', { avatar: next })
  },
})
</script>

<template>
  <div class="flex flex-col gap-3">
    <p v-if="agent.builtin" class="text-caption text-muted">{{ BUILTIN_TEXT }}</p>
    <div v-else class="flex flex-col gap-2">
      <span :id="labelId" class="text-label font-medium text-muted">{{ t('agents.subpanel.choosePortrait') }}</span>
      <AvatarPicker v-model="avatar" :label-id="labelId" :unavailable="owners" />
    </div>
  </div>
</template>
