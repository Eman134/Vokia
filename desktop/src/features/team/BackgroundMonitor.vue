<script setup lang="ts">
import { computed, onUnmounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { startVisibleInterval } from '../../ui/pageVisibility'
import { formatDurationMs } from '../usage/useUsageAnalytics'
import AgentPortrait from './AgentPortrait.vue'
import { agentName } from './agents'
import { backgroundJobCount, buildBackgroundJobs } from './backgroundJobs'
import type { Agent } from './events'
import { useFeed } from './useFeed'

const props = defineProps<{ agents: readonly Agent[]; itemId?: string }>()

const TICK_MS = 1000
const PORTRAIT_SIZE = 16
const MAX_HEADER_PORTRAITS = 4
const TOGGLE_CLASSES = `flex w-full min-w-0 cursor-pointer items-center gap-2 rounded-sm py-0.5 text-left text-tiny text-ink ${INK_FOCUS_CLASSES}`
const ROW_CLASSES = 'flex min-w-0 items-center gap-1.5 text-tiny tabular-nums'

const { t } = useI18n()
const feed = useFeed()
const open = ref(false)
const listId = useId()
const now = ref(Date.now())
// O evento de ferramenta não traz a hora de início: conta-se desde que o monitor viu o comando.
const startedAt = new Map<string, number>()
let stopTimer: (() => void) | null = null

const jobs = computed(() =>
  buildBackgroundJobs(
    props.agents,
    (agent) => feed.liveActivityOf(agent, props.itemId),
    (agent) => feed.childrenOf(agent),
  ),
)
const count = computed(() => backgroundJobCount(jobs.value))
const headerAgents = computed(() => jobs.value.slice(0, MAX_HEADER_PORTRAITS).map((job) => job.agent))
const firstCommand = computed(() => jobs.value.find((job) => job.commands.length > 0)?.commands[0]?.text)

function stopTicking(): void {
  stopTimer?.()
  stopTimer = null
}

watch(
  jobs,
  (current) => {
    const live = new Set(current.flatMap((job) => job.commands.map((command) => command.callId)))
    for (const callId of startedAt.keys()) {
      if (!live.has(callId)) startedAt.delete(callId)
    }
    for (const callId of live) {
      if (!startedAt.has(callId)) startedAt.set(callId, Date.now())
    }
    if (live.size > 0 && stopTimer === null) {
      now.value = Date.now()
      stopTimer = startVisibleInterval(() => (now.value = Date.now()), TICK_MS)
    } else if (live.size === 0) {
      stopTicking()
    }
    if (current.length === 0) open.value = false
  },
  { immediate: true },
)

onUnmounted(stopTicking)

function elapsedOf(callId: string): string {
  return formatDurationMs(now.value - (startedAt.get(callId) ?? now.value))
}
</script>

<template>
  <div
    v-if="jobs.length > 0"
    class="flex shrink-0 flex-col gap-1 border-t border-line bg-surface px-4 py-1.5"
    role="region"
    :aria-label="t('team.backgroundMonitor.aria')"
    data-testid="background-monitor"
  >
    <button
      type="button"
      :class="TOGGLE_CLASSES"
      :aria-expanded="open"
      :aria-controls="listId"
      :title="open ? t('team.backgroundMonitor.hide') : t('team.backgroundMonitor.show')"
      @click="open = !open"
    >
      <span class="size-1.5 shrink-0 motion-safe:animate-pulse rounded-full bg-ok" aria-hidden="true" />
      <span class="shrink-0 font-medium">{{ t('team.childrenTree.backgroundCount', { count }) }}</span>
      <span class="flex shrink-0 -space-x-1" aria-hidden="true">
        <AgentPortrait v-for="agent in headerAgents" :key="agent" :who="agent" :size="PORTRAIT_SIZE" />
      </span>
      <span v-if="!open && firstCommand" class="min-w-0 flex-1 truncate font-mono text-muted">{{ firstCommand }}</span>
      <svg
        class="ml-auto size-3.5 shrink-0 text-muted transition-transform duration-150 motion-reduce:transition-none"
        :class="open && 'rotate-180'"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="m18 15-6-6-6 6" />
      </svg>
    </button>
    <ul v-if="open" :id="listId" class="flex max-h-48 flex-col gap-2 overflow-y-auto pb-1">
      <li v-for="job in jobs" :key="job.agent" class="flex min-w-0 flex-col gap-0.5">
        <span class="flex min-w-0 items-center gap-1.5 text-tiny font-medium text-ink">
          <AgentPortrait :who="job.agent" :size="PORTRAIT_SIZE" class="shrink-0" />
          <span class="truncate">{{ agentName(job.agent) }}</span>
        </span>
        <ul class="flex min-w-0 flex-col gap-0.5 pl-5.5">
          <li v-for="command in job.commands" :key="command.callId" :class="ROW_CLASSES" data-testid="background-command">
            <span class="shrink-0 select-none font-mono text-muted" aria-hidden="true">$</span>
            <span class="min-w-0 flex-1 truncate font-mono text-ink" :title="command.text">{{ command.text }}</span>
            <span class="shrink-0 text-muted">{{ elapsedOf(command.callId) }}</span>
          </li>
          <li
            v-for="row in job.processes"
            :key="row.node.id"
            :class="ROW_CLASSES"
            :style="{ paddingLeft: `${row.depth * 14}px` }"
            data-testid="background-process"
          >
            <span class="shrink-0 select-none font-mono text-muted" aria-hidden="true">{{ row.isLast ? '└─' : '├─' }}</span>
            <span class="size-1.5 shrink-0 rounded-full" :class="row.presence.dot" aria-hidden="true" />
            <span class="min-w-0 truncate font-medium text-ink">{{ row.node.label }}</span>
            <span v-if="row.node.pid" class="shrink-0 font-mono text-muted">#{{ row.node.pid }}</span>
            <span class="shrink-0 text-muted">· {{ row.presence.label }}</span>
          </li>
        </ul>
      </li>
    </ul>
  </div>
</template>
