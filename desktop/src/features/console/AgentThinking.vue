<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AgentProfile } from '../team/teamApi'
import type { AgentState, ToolActivity, TurnActivity } from '../team/events'
import { activityRows, formatClock, summarizeThinking, type ActivityRowModel, type AgentNameOf, type CardTitleOf, type CriterionTextOf } from '../team/activitySummary'
import CompactToolRows from '../team/CompactToolRows.vue'
import AgentLiveTerminalCard from './AgentLiveTerminalCard.vue'
import AgentSubprocessTreeCard from '../team/AgentSubprocessTreeCard.vue'
import MarkdownText from '../team/MarkdownText.vue'
import TurnPlanCard from '../team/TurnPlanCard.vue'
import { useBacklog } from '../backlog/useBacklog'
import { useRoster } from '../team/useRoster'
import { useTurnPlans } from '../team/useTurnPlans'
import TemporaryOverrideBadge from '../agents/TemporaryOverrideBadge.vue'
import { useAgentRunningOn } from '../providers/useAgentRunningOn'
import { useTemporaryOverrides } from '../providers/useTemporaryOverrides'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { useProjects } from '../projects/useProjects'
import { stopAgentTurn } from '../team/teamApi'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { detectStalledCommand, formatStalledDuration } from '../team/stalledTask'
import { useFeed } from '../team/useFeed'
import { liveTimeline } from './liveTimeline'
import { useConsole } from './useConsole'

const props = defineProps<{ agent: AgentProfile; state: AgentState; since?: number; activity?: TurnActivity; itemId?: string; hideStop?: boolean }>()

const SENDING_LABEL = 'Enviando…'
const THINKING_LABEL = 'Pensando…'
const STOP_LABEL = 'Parar'
const STOP_ICON_PATH = 'M4.5 4.5h7v7h-7z'
const TICK_MS = 1000
const DOT_CLASSES = 'size-2 fill-current motion-reduce:animate-none'
const DOT_ANIMATIONS = ['animate-dot-1', 'animate-dot-2', 'animate-dot-3']

const { t, locale } = useI18n()
const timeFormat = computed(() => new Intl.DateTimeFormat(locale.value, { hour: '2-digit', minute: '2-digit' }))
const consoleStore = useConsole()
const backlog = useBacklog()
const roster = useRoster()
const turnPlans = useTurnPlans()
const projects = useProjects()
const feed = useFeed()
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
let timer: number | undefined

onMounted(() => {
  timer = window.setInterval(() => {
    now.value = Date.now()
  }, TICK_MS)
})
onUnmounted(() => clearInterval(timer))

type LiveSegment = { kind: 'text'; text: string } | { kind: 'tools'; tools: ToolActivity[]; rows: ActivityRowModel[] }

const cardTitleOf: CardTitleOf = (cardId) => backlog.items.find((item) => item.id === cardId)?.title
const agentNameOf: AgentNameOf = (id) => roster.profileOf(id)?.name
const criterionTextOf: CriterionTextOf = (artifactId, criterionId) => {
  const normalizedId = artifactId?.replace(/^plano-/, '')
  const item = normalizedId ? backlog.items.find((entry) => entry.id === normalizedId || entry.id === artifactId) : undefined
  return item?.criteria?.find((criterion) => criterion.id === criterionId)?.text
}

// Fora de 'thinking' (envio) o turno ainda não começou: sem isso, currentTurn devolve a resposta anterior.
const timelineSegments = computed<LiveSegment[]>(() => {
  if (props.state !== 'thinking') {
    return []
  }
  return liveTimeline(consoleStore.entriesOf(props.agent.id), props.activity?.tools ?? []).map((segment) =>
    segment.kind === 'text'
      ? segment
      : { kind: 'tools', tools: segment.tools, rows: activityRows(segment.tools, cardTitleOf, agentNameOf, criterionTextOf) },
  )
})

const thinkingPreview = computed(() =>
  props.state === 'thinking' && props.activity?.thinkingText
    ? summarizeThinking(props.activity.thinkingText, 140) || undefined
    : undefined,
)
const stepLabel = computed(() =>
  props.state === 'thinking' ? props.activity?.currentStepLabel?.trim() || undefined : undefined,
)
const stalledInfo = computed(() =>
  detectStalledCommand({
    working: props.state === 'thinking' || props.state === 'sending',
    entries: consoleStore.entriesOf(props.agent.id),
    activity: props.activity,
    now: now.value,
    since: props.since,
  }),
)
const stalledLabel = computed(() =>
  stalledInfo.value ? t('console.stalled', { time: formatStalledDuration(stalledInfo.value.elapsedMs) }) : null,
)
const stalledTooltip = computed(() =>
  stalledInfo.value
    ? t('console.stalledTitle', {
        time: formatStalledDuration(stalledInfo.value.elapsedMs),
        command: stalledInfo.value.commandLabel,
      })
    : undefined,
)
const activePlan = computed(() => {
  if (props.state !== 'thinking') return undefined
  const live = turnPlans.livePlanOf(props.agent.id, props.itemId)?.plan
  if (live && live.steps.length > 0) return live
  const fromActivity = props.activity?.plan
  return fromActivity && fromActivity.steps.length > 0 ? fromActivity : undefined
})

const label = computed(() => {
  if (props.state !== 'thinking') {
    return SENDING_LABEL
  }
  const base = stepLabel.value ?? THINKING_LABEL
  if (props.since === undefined) {
    return base
  }
  const clock = formatClock(Math.max(0, now.value - props.since))
  return stepLabel.value ? `${base} · ${clock}` : `${base} ${clock}`
})
</script>

<template>
  <div class="group flex min-w-0 max-w-xl flex-col gap-1">
    <span class="flex min-w-0 flex-wrap items-baseline gap-x-2 gap-y-0.5 text-caption text-muted">
      <span class="font-semibold text-ink" :title="agent.name">{{ agent.name }}</span>
      <span v-if="agent.title || agent.role" class="text-small text-muted">{{ agent.title || agent.role }}</span>
      <time v-if="since !== undefined" class="text-small tabular-nums text-muted">{{ timeFormat.format(since) }}</time>
      <span v-if="shownModel" class="text-small text-muted">· {{ shownModel }}</span>
      <TemporaryOverrideBadge
        v-if="override"
        :override="override"
        :restoring="Boolean(overrides.restoring[agent.id])"
        @restore="overrides.restore(agent.id)"
      />
      <button
        v-if="!hideStop"
        type="button"
        class="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-sm border border-line bg-surface px-1.5 py-0.5 text-tiny font-medium text-danger opacity-0 transition-opacity duration-150 hover:bg-danger-soft focus-visible:opacity-100 group-hover:opacity-100 disabled:opacity-40 motion-reduce:transition-none"
        :disabled="stopping"
        :title="`Parar ${agent.name}`"
        :aria-label="`Parar ${agent.name}`"
        data-testid="agent-thinking-stop"
        @click.stop="void stopAgent()"
      >
        <UiIcon :path="STOP_ICON_PATH" :size="10" />
        <span>{{ STOP_LABEL }}</span>
      </button>
    </span>
    <TurnPlanCard
      v-if="activePlan"
      :plan="activePlan"
      status="active"
      :project-id="projects.selected?.id"
      :agent="agent.id"
      :card-id="itemId"
    />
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
    <p v-if="thinkingPreview" class="line-clamp-2 min-w-0 text-caption italic text-muted/85">
      {{ thinkingPreview }}
    </p>
    <AgentLiveTerminalCard v-if="state === 'thinking'" :tools="activity?.tools ?? []" />
    <AgentSubprocessTreeCard v-if="state === 'thinking'" :agent-id="agent.id" />
    <span class="flex min-w-0 flex-wrap items-center gap-2 text-caption text-muted">
      <span class="min-w-0 truncate" :title="`${agent.name} · ${label}`" data-testid="agent-thinking-label">
        {{ label }}
      </span>
      <span
        v-if="stalledLabel"
        :title="stalledTooltip"
        data-testid="agent-thinking-stalled"
        class="shrink-0 rounded-sm border border-warn/40 bg-warn/15 px-1.5 py-0.5 font-mono text-tiny font-semibold text-warn"
      >
        {{ stalledLabel }}
      </span>
      <span class="flex shrink-0 items-center gap-1" aria-hidden="true">
        <UiHandLine v-for="animation in DOT_ANIMATIONS" :key="animation" variant="circle" :class="[DOT_CLASSES, animation]" />
      </span>
    </span>
  </div>
</template>
