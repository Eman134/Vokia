<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import AgentPortrait from '../team/AgentPortrait.vue'
import type { Agent } from '../team/events'
import type { BacklogItem } from '../backlog/backlogTypes'
import { DEFAULT_TASK_W } from './canvasLayout'

export interface CanvasTaskAgent {
  id: Agent
  name: string
  role: string
  modelLabel: string
  status: 'working' | 'waiting' | 'idle'
  stateLabel: string
  stalledLabel?: string
  stalledTooltip?: string
}

const CHEVRON_DOWN = 'M4.5 6L8 9.5 11.5 6'
const CHEVRON_UP = 'M4.5 10L8 6.5 11.5 10'
const OPEN_TASK_ICON = 'M6.5 3.5H3.5v9h9v-3M9 3.5h3.5V7M7.5 8.5l5-5'

const props = defineProps<{
  item: BacklogItem
  agents: readonly CanvasTaskAgent[]
  expanded: boolean
  hasPermission: boolean
  position: { x: number; y: number }
  stoppingAgents?: ReadonlySet<Agent>
}>()

const emit = defineEmits<{
  toggleExpand: []
  dragStart: [event: PointerEvent]
  openDetail: []
  stopAgent: [agent: Agent]
}>()

const { t } = useI18n()

const displayId = computed(() => props.item.publicId ?? props.item.id)

const badgeStatus = computed<'precisa de você' | 'trabalhando' | 'livre'>(() => {
  if (props.hasPermission || props.agents.some((a) => a.status === 'waiting')) {
    return 'precisa de você'
  }
  if (props.item.column === 'In progress' || props.agents.some((a) => a.status === 'working')) {
    return 'trabalhando'
  }
  return 'livre'
})

const badgeLabel = computed(() => {
  if (badgeStatus.value === 'precisa de você') return t('liveCanvas.badge.needsYou')
  if (badgeStatus.value === 'trabalhando') return t('liveCanvas.badge.working')
  if (props.item.column === 'Done') return t('liveCanvas.badge.done')
  return t('liveCanvas.badge.idle')
})

const criteria = computed(() => props.item.criteria ?? [])
const doneCriteria = computed(() => criteria.value.filter((c) => c.done).length)

const progressText = computed(() => {
  if (props.item.children && props.item.children.total > 0) {
    return t('liveCanvas.taskCard.stepsCount', {
      done: props.item.children.done,
      total: props.item.children.total,
    })
  }
  if (criteria.value.length > 0) {
    return t('liveCanvas.taskCard.stepsCount', {
      done: doneCriteria.value,
      total: criteria.value.length,
    })
  }
  return props.item.column ?? t('backlog.columns.backlog')
})
</script>

<template>
  <article
    :data-canvas-task-id="item.id"
    class="absolute z-7 flex cursor-grab select-none flex-col gap-3 rounded-md border bg-surface p-4 shadow-paper transition-colors active:cursor-grabbing"
    :class="[
      hasPermission
        ? 'border-warn'
        : expanded
          ? 'border-ink-pen'
          : 'border-line hover:border-graphite',
    ]"
    :style="{ left: `${position.x}px`, top: `${position.y}px`, width: `${DEFAULT_TASK_W}px` }"
    @pointerdown="emit('dragStart', $event)"
  >
    <header class="flex cursor-move items-center justify-between gap-2">
      <button
        type="button"
        :class="`cursor-pointer font-mono text-small text-faint hover:text-ink ${INK_FOCUS_CLASSES}`"
        :title="t('liveCanvas.taskCard.openDetail')"
        @click.stop="emit('openDetail')"
      >
        {{ displayId }}
      </button>
      <UiBadge :status="badgeStatus" :label="badgeLabel" />
    </header>

    <button
      type="button"
      class="cursor-pointer text-left"
      :title="t('liveCanvas.taskCard.openDetail')"
      @click.stop="emit('openDetail')"
    >
      <h2
        class="line-clamp-2 text-lead leading-snug font-semibold text-ink hover:underline"
      >
        {{ item.title }}
      </h2>
    </button>

    <ul v-if="criteria.length > 0" class="m-0 flex list-none flex-col gap-2 p-0 text-label text-muted">
      <li
        v-for="criterion in criteria.slice(0, 4)"
        :key="criterion.id"
        class="flex items-start gap-2 leading-snug"
        :class="criterion.done ? 'text-faint line-through' : 'text-ink'"
      >
        <span
          class="mt-0.5 grid size-4 shrink-0 place-items-center rounded-[3px] border text-[10px]"
          :class="criterion.done ? 'border-ok bg-mark-green text-mark-ink' : 'border-graphite'"
          aria-hidden="true"
        >
          {{ criterion.done ? '✓' : '' }}
        </span>
        <span class="min-w-0 flex-1 line-clamp-1">{{ criterion.text }}</span>
      </li>
    </ul>

    <div
      v-if="agents.length > 0"
      class="flex flex-col gap-2 rounded-sm border border-line bg-surface-2 px-3 py-2.5"
    >
      <div
        v-for="agent in agents"
        :key="agent.id"
        class="flex min-w-0 items-center gap-2 text-label"
      >
        <AgentPortrait :who="agent.id" :size="22" class="shrink-0" />
        <span class="truncate font-semibold text-ink">{{ agent.name }}</span>
        <span v-if="agent.role" class="truncate text-muted">{{ agent.role }}</span>
        <span
          v-if="agent.stalledLabel"
          :title="agent.stalledTooltip"
          data-testid="canvas-task-stalled"
          class="shrink-0 rounded-sm border border-warn/40 bg-warn/15 px-1.5 py-0.5 font-mono text-tiny font-semibold text-warn"
        >
          {{ agent.stalledLabel }}
        </span>
        <span class="ml-auto shrink-0 font-mono text-small text-faint">{{ agent.stateLabel }}</span>
        <button
          v-if="agent.status === 'working' || agent.status === 'waiting'"
          type="button"
          :disabled="stoppingAgents?.has(agent.id)"
          data-testid="canvas-task-stop-agent"
          class="shrink-0 cursor-pointer rounded-sm border border-danger/40 bg-danger/10 px-1.5 py-0.5 font-mono text-tiny font-semibold text-danger transition-colors hover:bg-danger/20 disabled:cursor-not-allowed disabled:opacity-60"
          @pointerdown.stop
          @click.stop="emit('stopAgent', agent.id)"
        >
          {{ stoppingAgents?.has(agent.id) ? t('liveCanvas.terminal.stopping') : t('liveCanvas.terminal.stop') }}
        </button>
      </div>
    </div>

    <footer class="flex items-center justify-between gap-2 pt-0.5">
      <span class="min-w-0 truncate font-mono text-small text-muted">
        {{ progressText }} · {{ t('liveCanvas.taskCard.agentsCount', { count: agents.length }, agents.length) }}
      </span>
      <div class="flex shrink-0 items-center gap-1.5">
        <button
          type="button"
          :class="`inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-sm border border-line bg-surface-2 px-2.5 text-label font-medium text-ink transition-colors hover:border-graphite hover:bg-hover ${INK_FOCUS_CLASSES}`"
          :title="t('liveCanvas.taskCard.openDetail')"
          data-testid="canvas-task-open"
          @click.stop="emit('openDetail')"
        >
          <UiIcon :path="OPEN_TASK_ICON" :size="14" />
          <span>{{ t('liveCanvas.taskCard.openTask') }}</span>
        </button>
        <button
          type="button"
          :disabled="agents.length === 0"
          :aria-expanded="expanded"
          :class="[
            'inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-sm border px-3 text-label font-medium transition-transform disabled:cursor-not-allowed disabled:opacity-45',
            INK_FOCUS_CLASSES,
            expanded
              ? 'border-line bg-surface-2 text-ink hover:border-graphite'
              : 'border-ink bg-ink text-bg shadow-paper active:translate-x-px active:translate-y-px active:shadow-none',
          ]"
          data-testid="canvas-task-toggle"
          @click.stop="emit('toggleExpand')"
        >
          <span>{{ expanded ? t('liveCanvas.taskCard.collapse') : t('liveCanvas.taskCard.expand') }}</span>
          <UiIcon :path="expanded ? CHEVRON_UP : CHEVRON_DOWN" :size="15" />
        </button>
      </div>
    </footer>
  </article>
</template>
