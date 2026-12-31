<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { TriangleAlert } from 'lucide-vue-next'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import { toMs } from '../../team/message/dayBreaks'
import EconomyModeIcon from '../../team/message/EconomyModeIcon.vue'
import { useRoster } from '../../team/useRoster'
import type { EphemeralRuntimeTurn } from './ephemeralApi'
import EphemeralSenderAvatar from './EphemeralSenderAvatar.vue'
import { roomProviderLabel } from './roomTurnTarget'

const props = defineProps<{
  turn: EphemeralRuntimeTurn
  providerLabel: string
  inline?: boolean
  displayName?: string
}>()

const emit = defineEmits<{
  resume: []
  discard: []
}>()

const { t } = useI18n()
const roster = useRoster()

const agent = computed(() => {
  const id = (props.turn.agentId ?? '').toLowerCase()
  if (!id) return undefined
  return roster.agents.find((candidate) => candidate.id.toLowerCase() === id || candidate.name.toLowerCase() === id)
})

const directProviderId = computed(() =>
  agent.value ? null : props.turn.providerId || props.turn.agentId || 'claude',
)

const avatarAgentId = computed(() => props.turn.agentId || props.turn.providerId || 'claude')

const agentName = computed(
  () =>
    props.displayName ||
    agent.value?.name ||
    props.turn.agentName ||
    (directProviderId.value ? roomProviderLabel(directProviderId.value) : props.providerLabel),
)

const agentRole = computed(() => agent.value?.role ?? '')

const modelMeta = computed(() => {
  if (directProviderId.value) return props.turn.model ?? ''
  const label = roomProviderLabel(props.turn.providerId ?? null)
  return props.turn.model ? `${label} · ${props.turn.model}` : label
})

const startedLabel = computed(() => {
  if (!props.turn.startedAt) return ''
  try {
    return new Date(toMs(props.turn.startedAt)).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  } catch {
    return ''
  }
})
</script>

<template>
  <!-- Em modo inline, complementa a própria mensagem do agente sem repetir avatar/cabeçalho. -->
  <div
    role="status"
    data-testid="ephemeral-turn-interrupted"
    :class="inline ? 'mt-1 flex min-w-0 flex-col items-start gap-1.5' : 'flex min-w-0 items-start gap-2'"
  >
    <EphemeralSenderAvatar v-if="!inline" :agent-id="avatarAgentId" :provider-id="directProviderId" />
    <div :class="inline ? 'flex min-w-0 flex-col items-start gap-1.5' : 'flex min-w-0 flex-1 flex-col gap-1.5'">
      <div v-if="!inline" class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-caption text-muted">
        <span class="text-control font-semibold text-ink">{{ agentName }}</span>
        <span v-if="agentRole" class="text-small text-muted">{{ agentRole }}</span>
        <time v-if="startedLabel" class="text-tiny tabular-nums text-faint">{{ startedLabel }}</time>
        <span v-if="modelMeta" class="inline-flex items-center gap-1 text-small text-muted">· {{ modelMeta }}<EconomyModeIcon live /></span>
      </div>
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
  </div>
</template>
