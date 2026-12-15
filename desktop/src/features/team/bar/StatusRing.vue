<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../AgentPortrait.vue'
import { useFeed } from '../useFeed'
import { useFlow } from '../useFlow'
import { useRoster } from '../useRoster'
import { useTeamStatus } from '../useTeamStatus'
import { activeToolSummary, type RowIconKind } from '../activitySummary'
import { ACTIVITY_ICON_PATHS } from '../activityIcons'
import { flowLabel } from '../flowSteps'
import { PAUSED_DOT_CLASS } from '../agentStateStyle'
import type { Agent } from '../events'
import { useAgentControl } from '../../panel/useAgentControl'
import { usePanelTab } from '../../panel/usePanelTab'
import { useBacklog } from '../../backlog/useBacklog'
import { MAX_PERCENT } from '../../usage/usagePlans'
import { DEFAULT_JITTER, sketchEllipse } from '../../../ui/sketch/sketchPath'
import VokiaDecisionRing from './VokiaDecisionRing.vue'

const MAX_PARALLEL_AVATARS = 4

const props = defineProps<{
  expanded: boolean
  collapsing: boolean
  canAsk: boolean
  hasDraft?: boolean
  decisionScore?: number | null
  decisionThinking?: boolean
  decisionSuggestion?: string | null
}>()

const { t } = useI18n()
const roster = useRoster()

const RING_BOX = 32
const RING_CENTER = RING_BOX / 2
const RING_RADIUS = 13
const RING_STROKE = 2.5
const RING_OFFSET = RING_CENTER - RING_RADIUS
const RING_SEED = 5
const RING_PATH = sketchEllipse(RING_RADIUS * 2, RING_RADIUS * 2, RING_SEED, DEFAULT_JITTER)
// O traço irregular não tem raio fixo: pathLength normaliza o comprimento e os dashes ficam em percentual.
const PATH_LENGTH = MAX_PERCENT
const SPINNING_ARC = PATH_LENGTH / 4
const FULL_RING_DASH = `${PATH_LENGTH} 0`
const DRAWING_RING_DASH = `${PATH_LENGTH} ${PATH_LENGTH}`
const SPINNING_RING_DASH = `${SPINNING_ARC} ${PATH_LENGTH - SPINNING_ARC}`

const SEGMENT_COUNT = 4

const feed = useFeed()
const flow = useFlow()
const statusStore = useTeamStatus()
const control = useAgentControl()
const panelTab = usePanelTab()
const backlog = useBacklog()
const needsYou = computed(() => !flow.active && statusStore.status === 'needs-you')
const showDecisionRing = computed(
  () => Boolean(props.hasDraft || props.decisionThinking || props.decisionScore != null) && !flow.active && statusStore.status !== 'working' && !needsYou.value,
)
const clampedScore = computed(() => {
  if (props.decisionScore == null) return 0
  return Math.max(0, Math.min(SEGMENT_COUNT, Math.round(props.decisionScore)))
})

const ringDashArray = computed(() => {
  if (flow.active) return `${flow.progress * PATH_LENGTH} ${PATH_LENGTH}`
  if (needsYou.value) return DRAWING_RING_DASH
  return statusStore.status === 'working' ? SPINNING_RING_DASH : FULL_RING_DASH
})
const stepTitle = computed(() =>
  flow.active ? t('team.statusRing.flowStep', { step: flow.step, total: flow.total, name: flow.names[flow.step - 1] }) : '',
)
const isParallel = computed(() => feed.activeAgents.length >= 2)
// Agentes "em espera" / pausados ficam à esquerda; trabalhando e mais recentes ficam à direita sobrepondo os anteriores.
const orderedParallelAgents = computed(() => {
  const rank = (agent: Agent): number => {
    if (control.isPaused(agent) || feed.stateOf(agent) === 'waiting') return 0
    return 1
  }
  return [...feed.activeAgents].sort((a, b) => rank(a.id) - rank(b.id))
})
const visibleParallelAgents = computed(() => orderedParallelAgents.value.slice(-MAX_PARALLEL_AVATARS))
const extraParallelCount = computed(() => Math.max(0, orderedParallelAgents.value.length - MAX_PARALLEL_AVATARS))
const parallelTooltip = computed(() =>
  feed.activeAgents
    .map((agent) => {
      const step = feed.stepLabelOf(agent.id)
      const stateText = control.isPaused(agent.id)
        ? t('team.statusRing.paused')
        : feed.permissions.some((p) => p.agent === agent.id)
          ? t('team.statusRing.waitingPermission')
          : feed.stateOf(agent.id) === 'waiting'
            ? (feed.waitingLabel(agent.id) ?? t('team.statusRing.waiting'))
            : step ?? t('team.statusRing.working')
      return `${agent.name}: ${stateText}`
    })
    .join('\n'),
)
function badgeForAgent(agentId: Agent) {
  return activeToolSummary(
    feed.liveActivityOf(agentId),
    (id) => backlog.items.find((item) => item.id === id)?.title,
    (id) => roster.nameOf(id),
  )
}

const parallelStepItems = computed<Array<{ icon: RowIconKind | null; label: string }>>(() => {
  const items: Array<{ icon: RowIconKind | null; label: string }> = []
  const seen = new Set<string>()
  const taskTitles: string[] = []
  for (const agent of feed.activeAgents) {
    const waiting = feed.stateOf(agent.id) === 'waiting' ? feed.waitingLabel(agent.id) : undefined
    const badge = waiting ? null : badgeForAgent(agent.id)
    const step = waiting ?? badge?.label ?? feed.stepLabelOf(agent.id)?.trim()
    if (step && !seen.has(step)) {
      seen.add(step)
      items.push({ icon: badge?.icon ?? null, label: step })
    }
    const itemId = feed.itemOf(agent.id)
    if (itemId) {
      const title = backlog.items.find((item) => item.id === itemId)?.title?.trim() ?? itemId
      if (title && !taskTitles.includes(title)) {
        taskTitles.push(title)
      }
    }
  }
  if (items.length > 0) {
    return items.slice(0, 2)
  }
  if (taskTitles.length > 0) {
    return [{ icon: null, label: taskTitles.slice(0, 2).join(' · ') }]
  }
  return [{ icon: null, label: t('team.statusRing.runningTasks') }]
})

const singleActiveIcon = computed<RowIconKind | null>(() => {
  if (isParallel.value || flow.flow !== null || statusStore.status !== 'working') return null
  const agent = feed.activeAgents[0]
  if (!agent || feed.stateOf(agent.id) === 'waiting') return null
  return badgeForAgent(agent.id)?.icon ?? null
})

function openNowPanel(): void {
  if (isParallel.value) {
    panelTab.openOn('agora')
  }
}

const statusLabel = computed(() => (flow.flow === null ? statusStore.statusText : flowLabel(flow.flow)))
const ringTitle = computed(() => {
  if (isParallel.value) return parallelTooltip.value
  if (showDecisionRing.value && props.decisionScore != null) {
    const hint = props.decisionSuggestion || t('team.decisionBadge.clearPrompt')
    return `Vokia Decision · ${clampedScore.value}/${SEGMENT_COUNT} · ${hint}`
  }
  return statusLabel.value
})

function dotClass(agent: Agent): string {
  if (control.isPaused(agent)) {
    return PAUSED_DOT_CLASS
  }
  if (feed.permissions.some((permission) => permission.agent === agent)) {
    return 'bg-danger motion-safe:animate-pulse'
  }
  return feed.stateOf(agent) === 'waiting' ? 'bg-warn' : 'bg-ok motion-safe:animate-pulse'
}
</script>

<template>
  <span
    class="inline-flex shrink-0 items-center"
    :class="isParallel ? 'cursor-pointer transition-opacity hover:opacity-85' : undefined"
    :role="isParallel ? 'button' : undefined"
    :tabindex="isParallel ? 0 : undefined"
    :aria-label="isParallel ? t('team.statusRing.openNowTab') : undefined"
    :title="ringTitle"
    @click.stop="openNowPanel"
    @keydown.enter.stop="openNowPanel"
    @keydown.space.prevent.stop="openNowPanel"
  >
    <span
      v-if="!isParallel"
      class="relative inline-flex size-7.5 shrink-0 items-center justify-center"
      data-testid="status-ring-circle"
    >
      <VokiaDecisionRing
        v-if="showDecisionRing"
        :score="clampedScore"
        :has-score="decisionScore != null"
        :thinking="decisionThinking"
      />
      <svg
        v-else
        class="size-full shrink-0"
        :class="{ 'animate-spin': !flow.active && statusStore.status === 'working' }"
        :viewBox="`0 0 ${RING_BOX} ${RING_BOX}`"
        fill="none"
        :stroke-width="RING_STROKE"
        aria-hidden="true"
      >
        <g :transform="`translate(${RING_OFFSET} ${RING_OFFSET})`">
          <path :d="RING_PATH" class="stroke-line" />
          <path
            :d="RING_PATH"
            :class="[statusStore.ring, needsYou && 'ring-draw']"
            :pathLength="PATH_LENGTH"
            stroke-linecap="round"
            :stroke-dasharray="ringDashArray"
          />
        </g>
      </svg>
    </span>
    <span v-else data-testid="agent-dash" class="flex shrink-0 items-center">
      <span
        v-if="extraParallelCount > 0"
        class="mr-1 inline-flex h-5 items-center rounded-full bg-surface-2 px-1.5 text-tiny font-semibold text-muted"
      >
        +{{ extraParallelCount }}
      </span>
      <span class="flex items-center -space-x-2.5">
        <span
          v-for="(agent, idx) in visibleParallelAgents"
          :key="agent.id"
          class="relative inline-flex rounded-full bg-surface ring-2 ring-surface transition-transform duration-150 hover:z-20"
          :style="{ zIndex: idx + 1 }"
        >
          <AgentPortrait :who="agent.id" :size="22" />
          <span
            class="absolute -right-0.5 -bottom-0.5 size-2 rounded-full ring-1 ring-surface"
            :class="dotClass(agent.id)"
            aria-hidden="true"
          />
        </span>
      </span>
    </span>
  </span>
  <span v-if="!expanded || flow.active || !canAsk" class="flex min-w-0 flex-col" :class="expanded ? undefined : 'pr-2'">
    <span
      v-if="isParallel"
      class="flex min-w-0 cursor-pointer items-center gap-1"
      :title="parallelTooltip"
      @click.stop="openNowPanel"
    >
      <span
        class="inline-flex min-w-0 items-center gap-1 text-label font-medium text-ink"
        :class="[collapsing ? 'overflow-hidden whitespace-nowrap' : 'truncate', { 'max-xl:hidden': !canAsk }]"
      >
        <template v-for="(stepItem, idx) in parallelStepItems" :key="idx">
          <span v-if="idx > 0" class="shrink-0 text-muted" aria-hidden="true">·</span>
          <svg
            v-if="stepItem.icon"
            class="size-3.5 shrink-0 fill-none stroke-current stroke-2 text-muted"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path :d="ACTIVITY_ICON_PATHS[stepItem.icon]" />
          </svg>
          <span class="truncate">{{ stepItem.label }}</span>
        </template>
      </span>
    </span>
    <span
      v-else
      class="inline-flex min-w-0 items-center gap-1 text-label font-semibold"
      :class="[
        statusStore.limitExhausted
          ? 'text-warn-text'
          : statusStore.status === 'working' || statusStore.status === 'needs-you'
            ? 'text-ink'
            : 'text-muted',
        collapsing ? 'overflow-hidden whitespace-nowrap' : 'truncate',
        { 'max-xl:hidden': !canAsk },
      ]"
      :title="statusLabel"
    >
      <svg
        v-if="singleActiveIcon"
        class="size-3.5 shrink-0 fill-none stroke-current stroke-2 text-muted"
        viewBox="0 0 24 24"
        aria-hidden="true"
      >
        <path :d="ACTIVITY_ICON_PATHS[singleActiveIcon]" />
      </svg>
      <span class="truncate">{{ statusLabel }}</span>
    </span>
    <span
      v-if="flow.active"
      class="text-meta text-muted max-lg:hidden"
      :class="collapsing ? 'overflow-hidden whitespace-nowrap' : 'truncate'"
      :title="stepTitle"
      >{{ stepTitle }}</span
    >
  </span>
</template>

<style scoped>
.ring-draw {
  animation: ring-draw 1.6s ease-out infinite;
}

@keyframes ring-draw {
  from {
    stroke-dashoffset: 100;
  }
  60%,
  to {
    stroke-dashoffset: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .ring-draw {
    animation: none;
  }
}
</style>
