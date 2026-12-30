<script setup lang="ts">
import { computed } from 'vue'
import UiStateGlyph from '../../ui/UiStateGlyph.vue'
import { useBacklog } from '../backlog/useBacklog'
import AgentLiveTerminalCard from '../console/AgentLiveTerminalCard.vue'
import {
  activityRows,
  summarizeThinking,
  type AgentNameOf,
  type CardTitleOf,
  type CriterionTextOf,
} from './activitySummary'
import {
  resolveAgentVisualState,
  type AgentVisualState,
  type AgentVisualStateKind,
} from './agentVisualState'
import CompactToolRows from './CompactToolRows.vue'
import type { ConsoleEntry, TurnActivity, TurnPlan } from './events'
import MarkdownText from './MarkdownText.vue'
import StalledBadge from './StalledBadge.vue'
import { detectStalledCommand } from './stalledTask'
import TurnPlanCard from './TurnPlanCard.vue'
import { useRoster } from './useRoster'

const STATUS_GLYPH_SIZE = 16
const HIGHER_THAN_STALLED: ReadonlySet<AgentVisualStateKind> = new Set([
  'paused',
  'error',
  'permission',
  'decision',
])

const props = withDefaults(
  defineProps<{
    agentId: string
    projectId: number | null
    roomId?: string
    itemId?: string
    activity?: TurnActivity
    plan?: TurnPlan
    showTools?: boolean
    showTerminal?: boolean
    showThinkingPreview?: boolean
    showPartialText?: boolean
    working: boolean
    now: number
    since?: number
    consoleEntries?: readonly ConsoleEntry[]
    statusLabel: string
    statusTitle?: string
    visualState?: AgentVisualState
    activityTestId?: string
    statusTestId?: string
    stalledTestId?: string
  }>(),
  {
    roomId: undefined,
    itemId: undefined,
    activity: undefined,
    plan: undefined,
    showTools: true,
    showTerminal: true,
    showThinkingPreview: true,
    showPartialText: true,
    since: undefined,
    consoleEntries: () => [],
    statusTitle: undefined,
    visualState: undefined,
    activityTestId: undefined,
    statusTestId: undefined,
    stalledTestId: undefined,
  },
)

const backlog = useBacklog()
const roster = useRoster()

const cardTitleOf: CardTitleOf = (cardId) => backlog.items.find((item) => item.id === cardId)?.title
const agentNameOf: AgentNameOf = (id) => roster.profileOf(id)?.name
const criterionTextOf: CriterionTextOf = (artifactId, criterionId) => {
  const normalizedId = artifactId?.replace(/^plano-/, '')
  const item = normalizedId
    ? backlog.items.find((entry) => entry.id === normalizedId || entry.id === artifactId)
    : undefined
  return item?.criteria?.find((criterion) => criterion.id === criterionId)?.text
}

const resolvedPlan = computed(() => {
  const candidate = props.plan ?? props.activity?.plan
  return candidate && candidate.steps.length > 0 ? candidate : undefined
})

const liveTools = computed(() => props.activity?.tools ?? [])
const liveRows = computed(() =>
  props.showTools && liveTools.value.length > 0
    ? activityRows(liveTools.value, cardTitleOf, agentNameOf, criterionTextOf)
    : [],
)

const liveThinkingPreview = computed(() =>
  props.showThinkingPreview && props.activity?.thinkingText
    ? summarizeThinking(props.activity.thinkingText, 140) || undefined
    : undefined,
)

const livePartialText = computed(() =>
  props.showPartialText && props.activity?.partialText?.trim()
    ? props.activity.partialText.trim()
    : undefined,
)

const stalledInfo = computed(() =>
  detectStalledCommand({
    working: props.working,
    entries: props.consoleEntries,
    activity: props.activity,
    now: props.now,
    since: props.since,
  }),
)

const resolvedVisualState = computed<AgentVisualState>(() => {
  if (props.visualState) {
    if (stalledInfo.value && !HIGHER_THAN_STALLED.has(props.visualState.kind) && props.visualState.kind !== 'stalled') {
      return resolveAgentVisualState({
        state: props.working ? 'thinking' : 'idle',
        stalled: true,
        stalledElapsedMs: stalledInfo.value.elapsedMs,
      })
    }
    return props.visualState
  }
  return resolveAgentVisualState({
    state: props.working ? 'thinking' : 'idle',
    activity: props.activity,
    stalled: stalledInfo.value !== null,
    stalledElapsedMs: stalledInfo.value?.elapsedMs,
    since: props.since,
    now: props.now,
  })
})
</script>

<template>
  <TurnPlanCard
    v-if="resolvedPlan"
    :plan="resolvedPlan"
    status="active"
    :project-id="projectId ?? undefined"
    :agent="agentId"
    :card-id="itemId"
  />
  <slot name="timeline">
    <ul
      v-if="liveRows.length > 0"
      class="mt-0.5 flex min-w-0 max-w-full flex-col gap-1 text-caption text-muted"
      :data-testid="activityTestId"
    >
      <CompactToolRows
        :tools="liveTools"
        :rows="liveRows"
        :card-title-of="cardTitleOf"
        :agent-name-of="agentNameOf"
        :criterion-text-of="criterionTextOf"
      />
    </ul>
  </slot>
  <p v-if="liveThinkingPreview" class="line-clamp-2 min-w-0 text-caption italic text-muted/85">
    {{ liveThinkingPreview }}
  </p>
  <AgentLiveTerminalCard v-if="showTerminal && liveTools.length > 0" :tools="liveTools" />
  <div v-if="livePartialText" class="min-w-0" data-testid="live-partial-text">
    <MarkdownText :text="livePartialText" :project-id="projectId" agent-mentions html-toggle />
  </div>
  <slot name="extra" />
  <span class="flex min-w-0 flex-wrap items-center gap-2 text-caption text-muted">
    <UiStateGlyph
      :state="resolvedVisualState.glyph"
      :tone="resolvedVisualState.tone"
      :still="resolvedVisualState.still"
      :wait-done="resolvedVisualState.waitDone"
      :wait-total="resolvedVisualState.waitTotal"
      :size="STATUS_GLYPH_SIZE"
      data-testid="live-turn-glyph"
    />
    <span
      class="min-w-0 truncate tabular-nums"
      :title="statusTitle"
      :data-testid="statusTestId"
    >
      {{ statusLabel }}
    </span>
    <StalledBadge
      v-if="stalledInfo"
      :info="stalledInfo"
      :project-id="projectId"
      :room-id="roomId"
      :agent="agentId"
      :item-id="itemId"
      :test-id="stalledTestId"
    />
  </span>
</template>
