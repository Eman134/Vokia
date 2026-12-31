<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import { useVisibleInterval } from '../../ui/pageVisibility'
import TemporaryOverrideBadge from '../agents/TemporaryOverrideBadge.vue'
import { useBacklog } from '../backlog/useBacklog'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { useProjects } from '../projects/useProjects'
import { useAgentRunningOn } from '../providers/useAgentRunningOn'
import { useTemporaryOverrides } from '../providers/useTemporaryOverrides'
import {
  activityRows,
  formatClock,
  type ActivityRowModel,
  type AgentNameOf,
  type CardTitleOf,
  type CriterionTextOf,
} from '../team/activitySummary'
import {
  formatTurnLabelWithClock,
  resolveAgentVisualState,
  resolveTurnStatusText,
  type AgentVisualState,
} from '../team/agentVisualState'
import { withAgentName } from '../team/agentVisualText'
import AgentSubprocessTreeCard from '../team/AgentSubprocessTreeCard.vue'
import CompactToolRows from '../team/CompactToolRows.vue'
import type { AgentState, ToolActivity, TurnActivity } from '../team/events'
import LiveTurnBody from '../team/LiveTurnBody.vue'
import MarkdownText from '../team/MarkdownText.vue'
import EconomyModeIcon from '../team/message/EconomyModeIcon.vue'
import { stopAgentTurn, type AgentProfile } from '../team/teamApi'
import { useActiveTurns } from '../team/useActiveTurns'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import { useTurnPlans } from '../team/useTurnPlans'
import UserReplyNote from '../workHub/ephemeral/UserReplyNote.vue'
import { liveTimeline } from './liveTimeline'
import { useConsole } from './useConsole'

const props = defineProps<{
  agent: AgentProfile
  state: AgentState
  since?: number
  activity?: TurnActivity
  itemId?: string
  hideStop?: boolean
}>()

const STOP_ICON_PATH = 'M4.5 4.5h7v7h-7z'
const TICK_MS = 1000

const { locale, t } = useI18n()
const timeFormat = computed(() => new Intl.DateTimeFormat(locale.value, { hour: '2-digit', minute: '2-digit' }))
const consoleStore = useConsole()
const backlog = useBacklog()
const roster = useRoster()
const turnPlans = useTurnPlans()
const projects = useProjects()
const feed = useFeed()
const activeTurns = useActiveTurns()
const overrides = useTemporaryOverrides()
const override = computed(() => overrides.byAgent(props.agent.id))
const runningOn = useAgentRunningOn()
const shownModel = computed(() => runningOn.of(props.agent.id)?.model || override.value?.model || props.agent.model)
const stopping = ref(false)
const now = ref(Date.now())

const activeChannelId = computed<number | undefined>(() => {
  if (feed.screen.kind !== 'channel') return undefined
  if (feed.screen.channel === GENERAL_CHANNEL_NAME) return GENERAL_CHANNEL_ID
  return typeof feed.screen.channel === 'number' ? feed.screen.channel : undefined
})

async function stopAgent(): Promise<void> {
  const projectId = projects.selected?.id
  if (stopping.value || projectId === undefined) return
  stopping.value = true
  try {
    await stopAgentTurn(projectId, props.agent.id, props.itemId, activeChannelId.value)
  } catch (error) {
    feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
  } finally {
    stopping.value = false
  }
}
useVisibleInterval(() => (now.value = Date.now()), TICK_MS)

type LiveSegment = { kind: 'text'; text: string } | { kind: 'tools'; tools: ToolActivity[]; rows: ActivityRowModel[] }

const cardTitleOf: CardTitleOf = (cardId) => backlog.items.find((item) => item.id === cardId)?.title
const agentNameOf: AgentNameOf = (id) => roster.profileOf(id)?.name
const criterionTextOf: CriterionTextOf = (artifactId, criterionId) => {
  const normalizedId = artifactId?.replace(/^plano-/, '')
  const item = normalizedId ? backlog.items.find((entry) => entry.id === normalizedId || entry.id === artifactId) : undefined
  return item?.criteria?.find((criterion) => criterion.id === criterionId)?.text
}

const consoleEntries = computed(() => consoleStore.entriesOf(props.agent.id))

// Fora de 'thinking' (envio) o turno ainda não começou: sem isso, currentTurn devolve a resposta anterior.
const hasPartialText = computed(() => Boolean(props.activity?.partialText?.trim()))
const timelineSegments = computed<LiveSegment[]>(() => {
  if (props.state !== 'thinking') return []
  return liveTimeline(consoleEntries.value, props.activity?.tools ?? [])
    .filter((segment) => !(hasPartialText.value && segment.kind === 'text'))
    .map((segment) =>
      segment.kind === 'text'
        ? segment
        : { kind: 'tools', tools: segment.tools, rows: activityRows(segment.tools, cardTitleOf, agentNameOf, criterionTextOf) },
    )
})

const stepLabel = computed(() =>
  props.state === 'thinking' ? props.activity?.currentStepLabel?.trim() || undefined : undefined,
)
const activePlan = computed(() => {
  if (props.state !== 'thinking') return undefined
  const live = turnPlans.livePlanOf(props.agent.id, props.itemId)?.plan
  if (live && live.steps.length > 0) return live
  const fromActivity = props.activity?.plan
  return fromActivity && fromActivity.steps.length > 0 ? fromActivity : undefined
})

const waitsToRead = computed(() => feed.waitsToReadMessage(props.agent.id, props.itemId))

const activeTurn = computed(() => {
  const projectId = projects.selected?.id ?? null
  return activeTurns.turns.find(
    (entry) => entry.kind === 'project' && entry.projectId === projectId && entry.agentId === props.agent.id,
  )
})

const visualState = computed<AgentVisualState>(() => {
  if (activeTurn.value?.visualState) return activeTurn.value.visualState
  return resolveAgentVisualState({
    state: props.state,
    agentName: props.agent.name,
    activity: props.activity,
    since: props.since,
    now: now.value,
  })
})

const label = computed(() => {
  const visual = visualState.value
  const base =
    activeTurn.value?.stepLabel ??
    resolveTurnStatusText(visual, t, { stepLabel: stepLabel.value })
  const clock = props.since !== undefined ? formatClock(Math.max(0, now.value - props.since)) : undefined
  return formatTurnLabelWithClock(base, visual, clock)
})
</script>

<template>
  <div class="group flex min-w-0 max-w-xl flex-col gap-1">
    <span class="flex min-w-0 flex-wrap items-baseline gap-x-2 gap-y-0.5 text-caption text-muted">
      <span class="font-semibold text-ink" :title="agent.name">{{ agent.name }}</span>
      <span v-if="agent.title || agent.role" class="text-small text-muted">{{ agent.title || agent.role }}</span>
      <time v-if="since !== undefined" class="text-small tabular-nums text-muted">{{ timeFormat.format(since) }}</time>
      <span v-if="shownModel" class="inline-flex items-center gap-1 text-small text-muted">· {{ shownModel }}<EconomyModeIcon live /></span>
      <TemporaryOverrideBadge
        v-if="override"
        :override="override"
        :restoring="Boolean(overrides.restoring[agent.id])"
        @restore="overrides.restore(agent.id)"
      />
      <button
        v-if="!hideStop"
        type="button"
        class="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface px-1.5 py-0.5 text-tiny font-medium text-danger transition-opacity duration-150 hover:bg-danger-soft disabled:cursor-not-allowed disabled:opacity-40 motion-reduce:transition-none"
        :disabled="stopping"
        :title="t('visualStates.actions.stopAgent', { name: agent.name })"
        :aria-label="t('visualStates.actions.stopAgent', { name: agent.name })"
        data-testid="agent-thinking-stop"
        @click.stop="void stopAgent()"
      >
        <UiIcon :path="STOP_ICON_PATH" :size="10" />
        <span>{{ t('visualStates.actions.stop') }}</span>
      </button>
    </span>

    <UserReplyNote v-if="state === 'thinking' && activity?.userReply" :text="activity.userReply" />
    <p v-else-if="state === 'thinking' && waitsToRead" class="text-caption text-muted" data-testid="agent-message-waiting">
      {{ t('workHub.messageWaitsCommand', { name: agent.name }) }}
    </p>

    <LiveTurnBody
      :agent-id="agent.id"
      :project-id="projects.selected?.id ?? null"
      :item-id="itemId"
      :activity="activity"
      :plan="activePlan"
      :show-tools="false"
      :show-terminal="state === 'thinking'"
      :show-thinking-preview="state === 'thinking'"
      :show-partial-text="state === 'thinking'"
      :working="state === 'thinking' || state === 'sending'"
      :now="now"
      :since="since"
      :console-entries="consoleEntries"
      :status-label="label"
      :status-title="withAgentName(agent.name, visualState, label, ' · ')"
      :visual-state="visualState"
      status-test-id="agent-thinking-label"
      stalled-test-id="agent-thinking-stalled"
    >
      <template #timeline>
        <template v-for="(segment, index) in timelineSegments" :key="index">
          <div v-if="segment.kind === 'text'" class="line-clamp-4 min-w-0">
            <MarkdownText :text="segment.text" agent-mentions />
          </div>
          <ul
            v-else-if="segment.rows.length > 0"
            class="mt-0.5 flex min-w-0 max-w-full flex-col gap-1 text-caption text-muted"
            data-testid="activity-live"
          >
            <CompactToolRows
              :tools="segment.tools"
              :rows="segment.rows"
              :card-title-of="cardTitleOf"
              :agent-name-of="agentNameOf"
              :criterion-text-of="criterionTextOf"
            />
          </ul>
        </template>
      </template>
      <template #extra>
        <AgentSubprocessTreeCard v-if="state === 'thinking'" :agent-id="agent.id" />
      </template>
    </LiveTurnBody>
  </div>
</template>
