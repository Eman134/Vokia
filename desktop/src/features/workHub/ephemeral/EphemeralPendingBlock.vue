<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import { startVisibleInterval } from '../../../ui/pageVisibility'
import { formatClock } from '../../team/activitySummary'
import {
  formatTurnLabelWithClock,
  resolveAgentVisualState,
  resolveTurnStatusText,
  type AgentVisualState,
} from '../../team/agentVisualState'
import LiveTurnBody from '../../team/LiveTurnBody.vue'
import EconomyModeIcon from '../../team/message/EconomyModeIcon.vue'
import { useActiveTurns } from '../../team/useActiveTurns'
import { useFeed } from '../../team/useFeed'
import { useRoster } from '../../team/useRoster'
import TemporaryOverrideBadge from '../../agents/TemporaryOverrideBadge.vue'
import { useTemporaryOverrides } from '../../providers/useTemporaryOverrides'
import EphemeralSenderAvatar from './EphemeralSenderAvatar.vue'
import { waitsToReadMessage, type PendingEphemeralTurn } from './ephemeralTurnState'
import { roomProviderLabel } from './roomTurnTarget'
import UserReplyNote from './UserReplyNote.vue'

const TICK_MS = 1000
const STOP_ICON_PATH = 'M4.5 4.5h7v7h-7z'

const props = defineProps<{
  roomId: string
  pendingTurn: PendingEphemeralTurn
  providerId?: string | null
  model?: string | null
  projectId: number | null
  stopping: boolean
}>()

const emit = defineEmits<{ stop: [] }>()

const { t } = useI18n()
const roster = useRoster()
const feed = useFeed()
const activeTurns = useActiveTurns()
const overrides = useTemporaryOverrides()
const now = ref(Date.now())
let stopTimer: (() => void) | null = null

function stopClock(): void {
  stopTimer?.()
  stopTimer = null
}

watch(
  () => props.pendingTurn.startedAt,
  () => {
    stopClock()
    now.value = Date.now()
    stopTimer = startVisibleInterval(() => (now.value = Date.now()), TICK_MS)
  },
  { immediate: true },
)

onUnmounted(stopClock)

function formatMsgTime(ts: number): string {
  if (!ts) return ''
  try {
    const ms = ts < 1e12 ? ts * 1000 : ts
    return new Date(ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  } catch {
    return ''
  }
}

const agent = computed(() => {
  const id = props.pendingTurn.targetAgentId.toLowerCase()
  return roster.agents.find((candidate) => candidate.id.toLowerCase() === id || candidate.name.toLowerCase() === id)
})
// Fora do elenco, quem responde é o modelo direto: mesma identidade que a mensagem terá quando ficar pronta.
const directProviderId = computed(() => (agent.value ? null : props.pendingTurn.providerId || props.providerId || props.pendingTurn.targetAgentId))
const agentName = computed(() => agent.value?.name ?? roomProviderLabel(directProviderId.value))
const agentRole = computed(() => agent.value?.role ?? '')
const override = computed(() => (agent.value ? overrides.byAgent(agent.value.id) : undefined))
// Provedor e modelo saem da mesma fonte: o turno, ou a sala enquanto ele não diz quem responde.
const modelMeta = computed(() => {
  const { providerId, model } = props.pendingTurn.providerId ? props.pendingTurn : props
  if (directProviderId.value) return model ?? ''
  const label = roomProviderLabel(providerId ?? null)
  return model ? `${label} · ${model}` : label
})
const liveStepLabel = computed(() => props.pendingTurn.activity?.currentStepLabel?.trim() || undefined)
const activeTurn = computed(() => {
  const turnKey = `room:${props.roomId}:${props.pendingTurn.targetAgentId}`
  return activeTurns.turns.find((entry) => entry.key === turnKey)
})
const visualState = computed<AgentVisualState>(() => {
  if (activeTurn.value?.visualState) return activeTurn.value.visualState
  const waitsPerm = feed.waitsPermission(props.roomId, props.pendingTurn)
  const state = waitsPerm ? 'waiting' : props.pendingTurn.phase === 'sending' ? 'sending' : 'thinking'
  return resolveAgentVisualState({
    state,
    agentName: agentName.value,
    activity: props.pendingTurn.activity,
    needsPermission: waitsPerm,
    since: props.pendingTurn.startedAt,
    now: now.value,
  })
})
const statusLabel = computed(() => {
  const visual = visualState.value
  const base =
    activeTurn.value?.stepLabel ??
    resolveTurnStatusText(visual, t, { stepLabel: liveStepLabel.value })
  const clock = formatClock(Math.max(0, now.value - props.pendingTurn.startedAt))
  return formatTurnLabelWithClock(base, visual, clock)
})
</script>

<template>
  <div
    data-testid="ephemeral-agent-responding"
    class="group flex min-w-0 items-start gap-2"
  >
    <EphemeralSenderAvatar :agent-id="pendingTurn.targetAgentId" :provider-id="directProviderId" live />
    <div class="flex min-w-0 flex-1 flex-col gap-1">
      <div class="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-caption text-muted">
        <span class="font-semibold text-ink">{{ agentName }}</span>
        <span v-if="agentRole" class="text-small text-muted">{{ agentRole }}</span>
        <time class="text-small tabular-nums text-muted">{{ formatMsgTime(pendingTurn.startedAt) }}</time>
        <span v-if="modelMeta" class="inline-flex items-center gap-1 text-small text-muted">· {{ modelMeta }}<EconomyModeIcon live /></span>
        <TemporaryOverrideBadge
          v-if="agent && override"
          :override="override"
          :restoring="Boolean(overrides.restoring[agent.id])"
          @restore="overrides.restore(agent.id)"
        />
        <button
          type="button"
          class="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface px-1.5 py-0.5 text-tiny font-medium text-danger transition-opacity duration-150 hover:bg-danger-soft disabled:cursor-not-allowed disabled:opacity-40 motion-reduce:transition-none"
          :disabled="stopping"
          :title="t('workHub.stopAgent', { name: agentName })"
          :aria-label="t('workHub.stopAgent', { name: agentName })"
          data-testid="ephemeral-stop-turn"
          @click.stop="emit('stop')"
        >
          <UiIcon :path="STOP_ICON_PATH" :size="10" />
          <span>{{ t('workHub.stop') }}</span>
        </button>
      </div>
      <UserReplyNote v-if="pendingTurn.activity?.userReply" :text="pendingTurn.activity.userReply" />
      <p v-else-if="waitsToReadMessage(pendingTurn)" class="text-caption text-muted" data-testid="ephemeral-message-waiting">
        {{ t('workHub.messageWaitsCommand', { name: agentName }) }}
      </p>
      <LiveTurnBody
        :agent-id="pendingTurn.targetAgentId"
        :project-id="projectId"
        :room-id="roomId"
        :activity="pendingTurn.activity"
        :working="true"
        :now="now"
        :since="pendingTurn.activityAt ?? pendingTurn.startedAt"
        :status-label="statusLabel"
        :visual-state="visualState"
        activity-test-id="ephemeral-activity-live"
        status-test-id="ephemeral-agent-status-label"
        stalled-test-id="ephemeral-agent-stalled"
      />
    </div>
  </div>
</template>
