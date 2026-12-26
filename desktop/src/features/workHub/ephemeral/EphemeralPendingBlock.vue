<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiHandLine from '../../../ui/UiHandLine.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import { startVisibleInterval } from '../../../ui/pageVisibility'
import { useBacklog } from '../../backlog/useBacklog'
import AgentLiveTerminalCard from '../../console/AgentLiveTerminalCard.vue'
import {
  activityRows,
  formatClock,
  summarizeThinking,
  type AgentNameOf,
  type CardTitleOf,
  type CriterionTextOf,
} from '../../team/activitySummary'
import ProviderIcon from '../../providers/ProviderIcon.vue'
import AgentPortrait from '../../team/AgentPortrait.vue'
import CompactToolRows from '../../team/CompactToolRows.vue'
import StalledBadge from '../../team/StalledBadge.vue'
import { detectStalledCommand } from '../../team/stalledTask'
import TurnPlanCard from '../../team/TurnPlanCard.vue'
import { useRoster } from '../../team/useRoster'
import type { PendingEphemeralTurn } from './ephemeralTurnState'
import { roomProviderLabel } from './roomTurnTarget'

const TICK_MS = 1000
const STOP_ICON_PATH = 'M4.5 4.5h7v7h-7z'
const STATUS_DOT_CLASSES =
  'absolute -right-0.5 -bottom-0.5 size-2 rounded-full bg-accent motion-reduce:animate-none animate-pulse'
const THINKING_DOT_CLASSES = 'size-2 fill-current motion-reduce:animate-none'
const THINKING_DOT_ANIMATIONS = ['animate-dot-1', 'animate-dot-2', 'animate-dot-3'] as const

const props = defineProps<{
  pendingTurn: PendingEphemeralTurn
  providerId?: string | null
  providerLabel: string
  model?: string | null
  directProvider?: boolean
  projectId: number | null
  stopping: boolean
}>()

const emit = defineEmits<{ stop: [] }>()

const { t } = useI18n()
const backlog = useBacklog()
const roster = useRoster()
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

const cardTitleOf: CardTitleOf = (cardId) => backlog.items.find((item) => item.id === cardId)?.title
const agentNameOf: AgentNameOf = (id) => roster.profileOf(id)?.name
const criterionTextOf: CriterionTextOf = (artifactId, criterionId) => {
  const normalizedId = artifactId?.replace(/^plano-/, '')
  const item = normalizedId
    ? backlog.items.find((entry) => entry.id === normalizedId || entry.id === artifactId)
    : undefined
  return item?.criteria?.find((criterion) => criterion.id === criterionId)?.text
}

const isKnownAgent = computed(() =>
  roster.agents.some(
    (a) =>
      a.id.toLowerCase() === props.pendingTurn.targetAgentId.toLowerCase() ||
      a.name.toLowerCase() === props.pendingTurn.targetAgentId.toLowerCase(),
  ),
)
const isDirect = computed(() => Boolean(props.directProvider) && !isKnownAgent.value)
const effectiveProviderId = computed(
  () => props.pendingTurn.providerId || props.providerId || props.pendingTurn.targetAgentId || 'claude',
)
const effectiveProviderLabel = computed(() =>
  props.pendingTurn.providerId ? roomProviderLabel(props.pendingTurn.providerId) : props.providerLabel,
)
const agentName = computed(() => {
  if (isDirect.value) return effectiveProviderLabel.value
  return roster.nameOf(props.pendingTurn.targetAgentId) || props.pendingTurn.targetAgentName || props.providerLabel
})
const agentRole = computed(() => {
  if (isDirect.value) return ''
  const id = props.pendingTurn.targetAgentId
  return roster.agents.find((a) => a.id === id || a.name.toLowerCase() === id.toLowerCase())?.role ?? ''
})
const modelMeta = computed(() => {
  const model = props.pendingTurn.model || props.model
  if (isDirect.value) return model || ''
  if (model) return `${effectiveProviderLabel.value} · ${model}`
  return agentName.value.toLowerCase() === effectiveProviderLabel.value.toLowerCase() ? '' : effectiveProviderLabel.value
})
const liveTools = computed(() => props.pendingTurn.activity?.tools ?? [])
const liveRows = computed(() =>
  liveTools.value.length > 0
    ? activityRows(liveTools.value, cardTitleOf, agentNameOf, criterionTextOf)
    : [],
)
const livePlan = computed(() => {
  const plan = props.pendingTurn.activity?.plan
  return plan && plan.steps.length > 0 ? plan : undefined
})
const liveThinkingPreview = computed(() =>
  props.pendingTurn.activity?.thinkingText
    ? summarizeThinking(props.pendingTurn.activity.thinkingText, 140) || undefined
    : undefined,
)
const liveStepLabel = computed(() => props.pendingTurn.activity?.currentStepLabel?.trim() || undefined)
const stalledInfo = computed(() =>
  detectStalledCommand({
    working: true,
    entries: [],
    activity: props.pendingTurn.activity,
    now: now.value,
    since: props.pendingTurn.startedAt,
  }),
)
const statusLabel = computed(() => {
  if (props.pendingTurn.phase === 'sending') return t('workHub.agentSending')
  const base = liveStepLabel.value ?? t('workHub.agentResponding')
  const clock = formatClock(Math.max(0, now.value - props.pendingTurn.startedAt))
  return liveStepLabel.value ? `${base} · ${clock}` : `${base} ${clock}`
})
</script>

<template>
  <div
    role="status"
    :aria-label="`${agentName} · ${statusLabel}`"
    data-testid="ephemeral-agent-responding"
    class="group flex min-w-0 items-start gap-2"
  >
    <span class="relative mt-0.5 flex shrink-0" aria-hidden="true">
      <span
        v-if="isDirect"
        class="inline-flex size-7 items-center justify-center rounded-full border border-line bg-surface"
      >
        <ProviderIcon :provider-id="effectiveProviderId" :size="16" />
      </span>
      <AgentPortrait v-else :who="pendingTurn.targetAgentId" :size="28" emotion="pensando" animated />
      <span :class="STATUS_DOT_CLASSES" />
    </span>
    <div class="flex min-w-0 flex-1 flex-col gap-1">
      <div class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5 text-caption text-muted">
        <span class="font-semibold text-ink">{{ agentName }}</span>
        <span v-if="agentRole" class="text-small text-muted">{{ agentRole }}</span>
        <time class="text-small tabular-nums text-muted">{{ formatMsgTime(pendingTurn.startedAt) }}</time>
        <span v-if="modelMeta" class="text-small text-muted">· {{ modelMeta }}</span>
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
      <TurnPlanCard
        v-if="livePlan"
        :plan="livePlan"
        status="active"
        :project-id="projectId ?? undefined"
        :agent="pendingTurn.targetAgentId"
      />
      <ul
        v-if="liveRows.length > 0"
        class="mt-0.5 flex min-w-0 max-w-full flex-col gap-1 text-caption text-muted"
        data-testid="ephemeral-activity-live"
      >
        <CompactToolRows
          :tools="liveTools"
          :rows="liveRows"
          :card-title-of="cardTitleOf"
          :agent-name-of="agentNameOf"
          :criterion-text-of="criterionTextOf"
        />
      </ul>
      <p v-if="liveThinkingPreview" class="line-clamp-2 min-w-0 text-caption italic text-muted/85">
        {{ liveThinkingPreview }}
      </p>
      <AgentLiveTerminalCard v-if="liveTools.length > 0" :tools="liveTools" />
      <span class="flex min-w-0 flex-wrap items-center gap-2 text-caption text-muted">
        <span class="min-w-0 truncate tabular-nums" data-testid="ephemeral-agent-status-label">
          {{ statusLabel }}
        </span>
        <StalledBadge
          v-if="stalledInfo"
          :info="stalledInfo"
          :project-id="projectId"
          :agent="pendingTurn.targetAgentId"
          test-id="ephemeral-agent-stalled"
        />
        <span class="flex shrink-0 items-center gap-1" aria-hidden="true">
          <UiHandLine
            v-for="animation in THINKING_DOT_ANIMATIONS"
            :key="animation"
            variant="circle"
            :class="[THINKING_DOT_CLASSES, animation]"
          />
        </span>
      </span>
    </div>
  </div>
</template>
