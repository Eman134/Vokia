<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import { useFollowEnd } from '../../ui/useFollowEnd'
import AgentPortrait from '../team/AgentPortrait.vue'
import { STATE_LABELS } from '../team/agentStateStyle'
import type { Agent, VokiaMessage } from '../team/events'
import { DEFAULT_RECIPIENT } from '../team/agents'
import { answerPermission, stopAgentTurn } from '../team/teamApi'
import { detectStalledCommand, formatStalledDuration } from '../team/stalledTask'
import { useFeed } from '../team/useFeed'
import { useRequests } from '../team/useRequests'
import { useRoster } from '../team/useRoster'
import { useRequestNotices } from '../balloon/useRequestNotices'
import { useProjects } from '../projects/useProjects'
import { currentTurn } from '../console/consoleTurn'
import { useConsole } from '../console/useConsole'
import {
  buildCanvasTerminalRows,
  type CanvasTerminalRow,
  type DiffTone,
  type NoteTone,
} from './canvasTerminalRows'

const PROMPT_MARK = '>'
const BRANCH = '⎿'
const CLOCK_TICK_MS = 1000

const TONE_CLASSES: Record<DiffTone, string> = {
  plain: '',
  add: 'bg-term-ok/15 text-term-ok px-1 rounded-[2px]',
  remove: 'bg-term-danger/15 text-term-danger px-1 rounded-[2px]',
}
const NOTE_CLASSES: Record<NoteTone, string> = {
  ok: 'border-term-ok/30 bg-term-ok/10 text-term-ok',
  danger: 'border-term-danger/30 bg-term-danger/10 text-term-danger',
  warn: 'border-term-warn/30 bg-term-warn/10 text-term-warn',
}
const TOOL_TONES = {
  write: { text: 'text-term-warn', dot: 'bg-term-warn' },
  command: { text: 'text-term-accent', dot: 'bg-term-accent' },
  read: { text: 'text-term-agent', dot: 'bg-term-agent' },
  default: { text: 'text-term-ok', dot: 'bg-term-ok' },
  failed: { text: 'text-term-danger', dot: 'bg-term-danger' },
} as const
const WRITE_TOOL_NAMES = new Set(['Write', 'Edit', 'MultiEdit'])
const COMMAND_TOOL_NAMES = new Set(['Bash', 'Run', 'Shell'])
const READ_TOOL_NAMES = new Set(['Read', 'Glob', 'Grep', 'LS', 'Search'])

function toolTone(name: string, status?: 'running' | 'ok' | 'failed') {
  if (status === 'failed') return TOOL_TONES.failed
  if (WRITE_TOOL_NAMES.has(name)) return TOOL_TONES.write
  if (COMMAND_TOOL_NAMES.has(name)) return TOOL_TONES.command
  if (READ_TOOL_NAMES.has(name)) return TOOL_TONES.read
  return TOOL_TONES.default
}

const props = defineProps<{
  taskId: string
  taskDisplayId: string
  agent: Agent
  agentName: string
  agentRole: string
  modelLabel: string
  rect: { x: number; y: number; w: number; h: number }
  overview: boolean
  interacting?: boolean
}>()

const emit = defineEmits<{
  dragStart: [event: PointerEvent]
  resizeStart: [event: PointerEvent]
}>()

const { t, locale } = useI18n()
const feed = useFeed()
const roster = useRoster()
const consoleStore = useConsole()
const projects = useProjects()
const requests = useRequests()
const notices = useRequestNotices()

const draft = ref('')
const now = ref(Date.now())
const busyPermission = ref(false)
const stoppingAgent = ref(false)
const scroller = ref<HTMLElement | null>(null)
const { onScroll, followEnd, jumpToEnd } = useFollowEnd(scroller)
let clock: ReturnType<typeof setInterval> | undefined

const timeFormat = computed(
  () => new Intl.DateTimeFormat(locale.value, { hour: '2-digit', minute: '2-digit' }),
)
function formatTime(time?: number): string {
  return time === undefined ? '' : timeFormat.value.format(time)
}

const entries = computed(() => consoleStore.entriesOf(props.agent))
const agentMessages = computed<VokiaMessage[]>(() =>
  feed.feed.filter(
    (entry): entry is VokiaMessage =>
      entry.type === 'message' &&
      (entry.from === props.agent || entry.to === props.agent) &&
      (entry.projectId === null || entry.projectId === projects.selected?.id),
  ),
)
const rows = computed<CanvasTerminalRow[]>(() =>
  buildCanvasTerminalRows({
    taskId: props.taskId,
    agent: props.agent,
    consoleEntries: entries.value,
    agentMessages: agentMessages.value,
    activeItemId: feed.itemOf(props.agent),
  }),
)
const pendingPermission = computed(
  () => feed.projectPermissions.find((perm) => perm.agent === props.agent) ?? null,
)
const working = computed(() => feed.activeAgents.some((profile) => profile.id === props.agent))
const activeTaskWorking = computed(
  () => working.value && (feed.itemOf(props.agent) === undefined || feed.itemOf(props.agent) === props.taskId),
)
const canQueue = computed(() => working.value && props.agent !== DEFAULT_RECIPIENT)
const activeActivity = computed(() => feed.liveActivityOf(props.agent, props.taskId))
const stalledInfo = computed(() =>
  detectStalledCommand({
    working: working.value,
    entries: entries.value,
    activity: activeActivity.value,
    now: now.value,
    since: feed.sinceOf(props.agent),
  }),
)
const stalledLabel = computed(() =>
  stalledInfo.value ? t('liveCanvas.terminal.stalled', { time: formatStalledDuration(stalledInfo.value.elapsedMs) }) : null,
)
const stalledTooltip = computed(() =>
  stalledInfo.value
    ? t('liveCanvas.terminal.stalledTitle', {
        time: formatStalledDuration(stalledInfo.value.elapsedMs),
        command: stalledInfo.value.commandLabel,
      })
    : undefined,
)

const statusDotClass = computed(() => {
  if (pendingPermission.value || stalledInfo.value) return 'bg-warn'
  if (activeTaskWorking.value) return 'bg-ok animate-pulse motion-reduce:animate-none'
  return 'bg-graphite-soft'
})

const cardBorderClass = computed(() => {
  if (pendingPermission.value || stalledInfo.value) return 'border-warn'
  if (activeTaskWorking.value) return 'border-ok/65'
  return 'border-line'
})

const progressText = computed(() => {
  if (!activeTaskWorking.value) return null
  const startedAt = currentTurn(entries.value)[0]?.time
  const seconds = startedAt === undefined ? null : Math.max(0, Math.floor((now.value - startedAt) / 1000))
  const label = STATE_LABELS[feed.stateOf(props.agent)]
  return seconds === null ? `${label}…` : `${label}… (${seconds}s)`
})

const overviewSpeaker = computed(() => {
  if (pendingPermission.value) {
    return { label: t('liveCanvas.badge.needsYou'), tone: 'bg-mark-yellow text-mark-ink' }
  }
  const last = rows.value[rows.value.length - 1]
  if (!last) return null
  if (last.type === 'prompt') return { label: t('liveCanvas.terminal.you'), tone: 'bg-accent-soft text-accent' }
  if (last.type === 'delegation') {
    return {
      label: t('liveCanvas.terminal.fromSender', { name: roster.nameOf(last.fromAgent) }),
      tone: 'bg-accent-soft text-accent',
    }
  }
  if (last.type === 'agent') {
    return {
      label: props.agentName,
      tone: last.isError ? 'bg-mark-pink text-mark-ink' : 'bg-ok-soft text-ok',
    }
  }
  return { label: props.agentName, tone: 'bg-surface-2 text-muted' }
})

const overviewSummary = computed(() => {
  if (pendingPermission.value) {
    return `${t('liveCanvas.terminal.awaitingPermission')}: ${pendingPermission.value.detail}`
  }
  const last = rows.value[rows.value.length - 1]
  if (!last) return t('console.empty')
  if (last.type === 'tool') return `${last.name}(${last.argument ?? ''})`
  if (
    last.type === 'agent' ||
    last.type === 'prompt' ||
    last.type === 'delegation' ||
    last.type === 'note'
  ) {
    return last.text
  }
  if (last.type === 'result') return last.lines[0]?.text ?? ''
  return last.lines[0] ?? ''
})

async function respondPermission(allow: boolean): Promise<void> {
  const perm = pendingPermission.value
  if (!perm || busyPermission.value) return
  busyPermission.value = true
  try {
    await answerPermission(perm.id, allow, false)
  } finally {
    busyPermission.value = false
  }
}

async function stopAgent(): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined || stoppingAgent.value) return
  stoppingAgent.value = true
  try {
    await stopAgentTurn(projectId, props.agent, props.taskId)
  } finally {
    stoppingAgent.value = false
  }
}

async function send(mode: 'queue' | 'now' = 'queue'): Promise<void> {
  const text = draft.value.trim()
  if (!text) return
  const pending = draft.value
  draft.value = ''
  const accepted = await requests.send(text, props.agent, {
    itemId: props.taskId,
    userAuthored: true,
    force: mode === 'now' ? 'now' : undefined,
    onEnqueued: notices.announceSent,
    onQueued: notices.markBackendQueued,
  })
  if (!accepted) draft.value = pending
}

watch(
  [() => props.agent, () => props.taskId, () => projects.selected?.id],
  () => {
    void consoleStore.load(props.agent)
    void feed.ensureThreadHistory(props.taskId)
    void nextTick().then(jumpToEnd)
  },
  { immediate: true },
)
watch(() => rows.value.length, followEnd)

onMounted(() => {
  void followEnd()
  clock = setInterval(() => {
    now.value = Date.now()
  }, CLOCK_TICK_MS)
})
onUnmounted(() => clearInterval(clock))
</script>

<template>
  <section
    :data-canvas-terminal-key="`${taskId}:${agent}`"
    class="group absolute z-8 flex select-none flex-col overflow-hidden rounded-md border bg-surface shadow-paper"
    :class="cardBorderClass"
    :style="{
      left: `${rect.x}px`,
      top: `${rect.y}px`,
      width: `${rect.w}px`,
      height: `${rect.h}px`,
    }"
  >
    <header
      class="flex shrink-0 cursor-move select-none items-center gap-2.5 border-b border-line bg-surface px-3.5 py-2.5"
      @pointerdown="emit('dragStart', $event)"
    >
      <AgentPortrait :who="agent" :size="28" live class="shrink-0" />
      <div class="flex min-w-0 flex-1 flex-col gap-0.5">
        <div class="flex min-w-0 items-center gap-1.5">
          <span class="size-2 shrink-0 rounded-full" :class="statusDotClass" aria-hidden="true" />
          <span class="truncate text-body font-semibold text-ink">{{ agentName }}</span>
          <span
            v-if="agentRole"
            class="shrink-0 rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-small font-medium text-muted"
          >
            {{ agentRole }}
          </span>
        </div>
        <span class="truncate font-mono text-small text-faint">
          {{ modelLabel }} · {{ taskDisplayId }}
        </span>
      </div>
      <UiBadge v-if="pendingPermission" status="precisa de você" :label="t('liveCanvas.badge.needsYou')" />
      <span
        v-if="stalledLabel"
        :title="stalledTooltip"
        data-testid="canvas-terminal-stalled"
        class="shrink-0 rounded-sm border border-warn/40 bg-warn/15 px-1.5 py-0.5 font-mono text-tiny font-semibold text-warn"
      >
        {{ stalledLabel }}
      </span>
      <button
        v-if="working"
        type="button"
        :disabled="stoppingAgent"
        data-testid="canvas-terminal-stop"
        class="shrink-0 cursor-pointer rounded-sm border border-danger/40 bg-danger/10 px-2 py-1 font-mono text-tiny font-semibold text-danger transition-colors hover:bg-danger/20 disabled:cursor-not-allowed disabled:opacity-60"
        @pointerdown.stop
        @click.stop="stopAgent"
      >
        {{ stoppingAgent ? t('liveCanvas.terminal.stopping') : t('liveCanvas.terminal.stop') }}
      </button>
      <span
        v-else-if="activeTaskWorking"
        class="shrink-0 rounded-sm bg-ok-soft px-2 py-0.5 text-small font-medium text-ok"
      >
        {{ STATE_LABELS[feed.stateOf(agent)] }}
      </span>
    </header>

    <div
      v-if="overview"
      class="flex flex-1 cursor-move select-none flex-col justify-between bg-surface p-4 text-ink"
      @pointerdown="emit('dragStart', $event)"
    >
      <div class="flex items-center gap-3">
        <AgentPortrait :who="agent" :size="36" />
        <div class="min-w-0 flex-1">
          <p class="truncate text-card-title font-semibold text-ink">{{ agentName }}</p>
          <p v-if="agentRole" class="truncate text-body text-muted">{{ agentRole }}</p>
        </div>
        <span
          v-if="overviewSpeaker"
          class="shrink-0 rounded-sm px-2 py-0.5 text-small font-semibold"
          :class="overviewSpeaker.tone"
        >
          {{ overviewSpeaker.label }}
        </span>
      </div>
      <p class="line-clamp-4 text-body leading-relaxed text-muted">{{ overviewSummary }}</p>
      <p class="truncate font-mono text-label text-faint">
        {{ modelLabel }} · {{ progressText ?? t('liveCanvas.badge.idle') }}
      </p>
    </div>

    <template v-else>
      <div
        class="flex shrink-0 cursor-move select-none items-center justify-between gap-2 border-b border-term-line bg-term-surface px-3.5 py-1.5"
        @pointerdown="emit('dragStart', $event)"
      >
        <div class="flex min-w-0 items-center gap-2">
          <span class="flex shrink-0 items-center gap-1" aria-hidden="true">
            <span class="size-2 rounded-full bg-term-danger/85" />
            <span class="size-2 rounded-full bg-term-warn/85" />
            <span class="size-2 rounded-full bg-term-ok/85" />
          </span>
          <span class="truncate font-mono text-small text-term-muted">
            {{ agentName.toLowerCase() }} ~ {{ taskDisplayId }}
          </span>
        </div>
        <span v-if="progressText" class="shrink-0 font-mono text-tiny font-medium text-term-ok">
          {{ progressText }}
        </span>
      </div>

      <div
        v-if="pendingPermission"
        class="flex shrink-0 select-none items-center justify-between gap-2 border-b border-line bg-mark-yellow px-3.5 py-2 text-small text-mark-ink"
      >
        <span class="min-w-0 truncate font-mono text-small font-semibold" :title="pendingPermission.detail">
          {{ pendingPermission.detail }}
        </span>
        <div class="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            :disabled="busyPermission"
            class="h-6.5 cursor-pointer rounded-sm bg-mark-ink px-2.5 text-small font-medium text-paper disabled:cursor-not-allowed disabled:opacity-50"
            @click.stop="respondPermission(true)"
          >
            {{ t('liveCanvas.terminal.allow') }}
          </button>
          <button
            type="button"
            :disabled="busyPermission"
            class="h-6.5 cursor-pointer rounded-sm border border-mark-ink/25 px-2.5 text-small font-medium text-mark-ink disabled:cursor-not-allowed disabled:opacity-50"
            @click.stop="respondPermission(false)"
          >
            {{ t('liveCanvas.terminal.deny') }}
          </button>
        </div>
      </div>

      <div
        ref="scroller"
        :data-terminal-selectable="interacting ? undefined : 'true'"
        class="min-h-0 flex-1 overflow-y-auto bg-term-bg px-3.5 py-3 font-mono text-caption leading-relaxed text-term-ink"
        :class="interacting ? 'select-none' : 'select-text cursor-text'"
        @scroll="onScroll"
      >
        <p v-if="rows.length === 0 && progressText === null" class="text-term-muted">
          {{ t('console.empty') }}
        </p>
        <ol class="m-0 flex list-none flex-col gap-2 p-0">
          <li v-for="row in rows" :key="row.key" :data-kind="row.type">
            <div
              v-if="row.type === 'prompt'"
              class="rounded-sm border-l-2 border-term-user bg-term-user/12 px-2.5 py-2"
            >
              <div class="flex items-center gap-1.5">
                <span
                  class="inline-flex items-center gap-1 rounded-[4px] bg-term-user/22 px-1.5 py-0.5 text-tiny font-semibold text-term-user"
                >
                  <span class="select-none" aria-hidden="true">{{ PROMPT_MARK }}</span>
                  {{ t('liveCanvas.terminal.you') }}
                </span>
                <span v-if="row.time" class="ml-auto text-tiny tabular-nums text-term-muted/75">
                  {{ formatTime(row.time) }}
                </span>
              </div>
              <div class="mt-1.5 wrap-break-word whitespace-pre-wrap text-term-ink">
                {{ row.text }}
              </div>
            </div>

            <div
              v-else-if="row.type === 'delegation'"
              class="rounded-sm border-l-2 border-term-accent bg-term-accent/10 px-2.5 py-2"
            >
              <div class="flex items-center gap-1.5">
                <span
                  class="inline-flex items-center gap-1 rounded-[4px] bg-term-accent/20 px-1.5 py-0.5 text-tiny font-semibold text-term-accent"
                >
                  <span class="select-none" aria-hidden="true">←</span>
                  {{ t('liveCanvas.terminal.fromSender', { name: roster.nameOf(row.fromAgent) }) }}
                </span>
                <span v-if="row.time" class="ml-auto text-tiny tabular-nums text-term-muted/75">
                  {{ formatTime(row.time) }}
                </span>
              </div>
              <div class="mt-1.5 wrap-break-word whitespace-pre-wrap text-term-ink">
                {{ row.text }}
              </div>
            </div>

            <div
              v-else-if="row.type === 'agent'"
              class="rounded-sm border-l-2 px-2.5 py-2"
              :class="
                row.isError
                  ? 'border-term-danger bg-term-danger/12'
                  : 'border-term-agent bg-term-agent/10'
              "
            >
              <div class="flex flex-wrap items-center gap-1.5">
                <span
                  class="inline-flex items-center gap-1.5 rounded-[4px] px-1.5 py-0.5 text-tiny font-semibold"
                  :class="
                    row.isError
                      ? 'bg-term-danger/22 text-term-danger'
                      : 'bg-term-agent/20 text-term-agent'
                  "
                >
                  <span
                    class="size-1.5 rounded-full"
                    :class="row.isError ? 'bg-term-danger' : 'bg-term-agent'"
                    aria-hidden="true"
                  />
                  {{ agentName }}
                  <template v-if="row.isError">· {{ t('liveCanvas.terminal.error') }}</template>
                  <template v-else-if="row.toAgent">
                    · {{ t('liveCanvas.terminal.toRecipient', { name: roster.nameOf(row.toAgent) }) }}
                  </template>
                </span>
                <span v-if="row.time" class="ml-auto text-tiny tabular-nums text-term-muted/75">
                  {{ formatTime(row.time) }}
                </span>
              </div>
              <div
                class="mt-1.5 wrap-break-word whitespace-pre-wrap"
                :class="row.isError ? 'text-term-danger' : 'text-term-ink'"
              >
                {{ row.text }}
              </div>
            </div>

            <div v-else-if="row.type === 'tool'" class="flex items-start gap-2 px-1 py-0.5">
              <span
                class="mt-2 size-1.5 shrink-0 rounded-full"
                :class="toolTone(row.name, row.status).dot"
                aria-hidden="true"
              />
              <span class="min-w-0 wrap-break-word">
                <b :class="toolTone(row.name, row.status).text">{{ row.name }}</b>
                <span v-if="row.argument" class="text-term-muted">({{ row.argument }})</span>
              </span>
            </div>

            <div
              v-else-if="row.type === 'result'"
              class="ml-2 flex gap-1.5 border-l border-term-line pl-2.5"
              :class="row.failed ? 'text-term-danger' : 'text-term-muted'"
            >
              <span class="select-none opacity-70" aria-hidden="true">{{ BRANCH }}</span>
              <div class="min-w-0 flex-1">
                <div
                  v-for="(line, index) in row.lines"
                  :key="index"
                  class="wrap-break-word whitespace-pre-wrap"
                  :class="TONE_CLASSES[line.tone]"
                >
                  {{ line.text }}
                </div>
              </div>
            </div>

            <div v-else-if="row.type === 'diff'" class="ml-4 border-l border-term-ok/40 pl-2.5">
              <div
                v-for="(line, index) in row.lines"
                :key="index"
                class="wrap-break-word whitespace-pre-wrap"
                :class="TONE_CLASSES.add"
              >
                {{ line }}
              </div>
            </div>

            <div
              v-else
              class="rounded-xs border px-2.5 py-1 text-small font-medium"
              :class="NOTE_CLASSES[row.tone]"
            >
              {{ row.text }}
            </div>
          </li>
        </ol>
        <p
          v-if="progressText !== null"
          class="mt-2.5 inline-flex items-center gap-2 rounded-xs bg-term-agent/12 px-2.5 py-1 text-small text-term-agent"
          role="status"
        >
          <span
            class="size-1.5 shrink-0 animate-pulse rounded-full bg-term-agent motion-reduce:animate-none"
            aria-hidden="true"
          />
          {{ progressText }}
        </p>
      </div>

      <form
        class="flex h-10.5 shrink-0 items-center gap-1.5 border-t border-term-line bg-term-surface px-3.5"
        @submit.prevent="send('queue')"
      >
        <span class="select-none font-mono text-body font-bold text-term-user" aria-hidden="true">{{ PROMPT_MARK }}</span>
        <input
          v-model="draft"
          type="text"
          class="min-w-0 flex-1 select-text bg-transparent font-mono text-caption text-term-ink placeholder:text-term-muted/65 focus:outline-none"
          :aria-label="t('console.talkToPlaceholder', { name: agentName })"
          :placeholder="t('console.talkToPlaceholder', { name: agentName })"
        />
        <template v-if="draft.trim().length > 0">
          <button
            v-if="canQueue"
            type="button"
            data-testid="canvas-terminal-send-now"
            class="shrink-0 cursor-pointer rounded-sm border border-term-warn/45 bg-term-warn/15 px-2 py-1 font-mono text-tiny font-semibold text-term-warn transition-colors hover:bg-term-warn/25"
            @click="send('now')"
          >
            {{ t('liveCanvas.terminal.sendNow') }}
          </button>
          <button
            type="submit"
            data-testid="canvas-terminal-send"
            class="shrink-0 cursor-pointer rounded-sm bg-term-user/22 px-2 py-1 font-mono text-tiny font-semibold text-term-user transition-colors hover:bg-term-user/35"
          >
            {{ canQueue ? t('liveCanvas.terminal.queue') : t('liveCanvas.terminal.send') }}
          </button>
        </template>
      </form>
    </template>

    <div
      class="absolute right-0 bottom-0 size-4 cursor-nwse-resize select-none opacity-0 transition-opacity group-hover:opacity-100"
      aria-hidden="true"
      @pointerdown.stop="emit('resizeStart', $event)"
    >
      <span class="absolute right-1.5 bottom-1.5 block size-2 border-r-2 border-b-2 border-term-muted" />
    </div>
  </section>
</template>
