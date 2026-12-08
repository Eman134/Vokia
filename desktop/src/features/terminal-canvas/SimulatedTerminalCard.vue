<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import { useFollowEnd } from '../../ui/useFollowEnd'
import AgentPortrait from '../team/AgentPortrait.vue'
import { STATE_LABELS } from '../team/agentStateStyle'
import type { Agent } from '../team/events'
import { answerPermission } from '../team/teamApi'
import { useFeed } from '../team/useFeed'
import { useRequests } from '../team/useRequests'
import { useRequestNotices } from '../balloon/useRequestNotices'
import { useProjects } from '../projects/useProjects'
import { currentTurn } from '../console/consoleTurn'
import { buildRows, type DiffTone, type NoteTone } from '../console/terminalRows'
import { useConsole } from '../console/useConsole'

const PROMPT_MARK = '>'
const BRANCH = '⎿'
const USER = 'user'
const CLOCK_TICK_MS = 1000

const TONE_CLASSES: Record<DiffTone, string> = {
  plain: '',
  add: 'bg-term-ok/15 text-term-ok',
  remove: 'bg-term-danger/15 text-term-danger',
}
const NOTE_CLASSES: Record<NoteTone, string> = {
  ok: 'text-term-ok',
  danger: 'text-term-danger',
  warn: 'text-term-warn',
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
}>()

const emit = defineEmits<{
  dragStart: [event: PointerEvent]
  resizeStart: [event: PointerEvent]
}>()

const { t } = useI18n()
const feed = useFeed()
const consoleStore = useConsole()
const projects = useProjects()
const requests = useRequests()
const notices = useRequestNotices()

const draft = ref('')
const now = ref(Date.now())
const busyPermission = ref(false)
const scroller = ref<HTMLElement | null>(null)
const { onScroll, followEnd, jumpToEnd } = useFollowEnd(scroller)
let clock: ReturnType<typeof setInterval> | undefined

const entries = computed(() => consoleStore.entriesOf(props.agent))
const prompts = computed(() =>
  feed.feed.flatMap((entry) =>
    entry.type === 'message' &&
    entry.from === USER &&
    entry.to === props.agent &&
    (entry.projectId === null || entry.projectId === projects.selected?.id)
      ? [{ time: entry.time, text: entry.text }]
      : [],
  ),
)
const rows = computed(() => buildRows(entries.value, prompts.value))
const pendingPermission = computed(
  () => feed.projectPermissions.find((perm) => perm.agent === props.agent) ?? null,
)
const working = computed(() => feed.activeAgents.some((profile) => profile.id === props.agent))

const statusDotClass = computed(() => {
  if (pendingPermission.value) return 'bg-warn'
  if (working.value) return 'bg-ok'
  return 'bg-graphite-soft'
})

const progressText = computed(() => {
  if (!working.value) return null
  const startedAt = currentTurn(entries.value)[0]?.time
  const seconds = startedAt === undefined ? null : Math.max(0, Math.floor((now.value - startedAt) / 1000))
  const label = STATE_LABELS[feed.stateOf(props.agent)]
  return seconds === null ? `${label}…` : `${label}… (${seconds}s)`
})

const overviewSummary = computed(() => {
  if (pendingPermission.value) {
    return `${t('liveCanvas.terminal.awaitingPermission')}: ${pendingPermission.value.detail}`
  }
  const last = rows.value[rows.value.length - 1]
  if (!last) return t('console.empty')
  if (last.type === 'tool') return `${last.name}(${last.argument ?? ''})`
  if (last.type === 'agent' || last.type === 'prompt' || last.type === 'note') return last.text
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

async function send(): Promise<void> {
  const text = draft.value.trim()
  if (!text) return
  const pending = draft.value
  draft.value = ''
  const accepted = await requests.send(text, props.agent, {
    itemId: props.taskId,
    userAuthored: true,
    onEnqueued: notices.announceSent,
    onQueued: notices.markBackendQueued,
  })
  if (!accepted) draft.value = pending
}

watch(
  [() => props.agent, () => projects.selected?.id],
  () => {
    void consoleStore.load(props.agent)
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
    class="group absolute z-8 flex flex-col overflow-hidden rounded-md border bg-surface shadow-paper"
    :class="pendingPermission ? 'border-warn' : 'border-line'"
    :style="{
      left: `${rect.x}px`,
      top: `${rect.y}px`,
      width: `${rect.w}px`,
      height: `${rect.h}px`,
    }"
  >
    <header
      class="flex shrink-0 cursor-move select-none items-center gap-2 border-b border-line bg-surface px-2.5 py-1.5"
      @pointerdown="emit('dragStart', $event)"
    >
      <AgentPortrait :who="agent" :size="22" live class="shrink-0" />
      <div class="flex min-w-0 flex-1 flex-col">
        <div class="flex min-w-0 items-center gap-1.5">
          <span class="size-1.5 shrink-0 rounded-full" :class="statusDotClass" aria-hidden="true" />
          <span class="truncate text-label font-semibold text-ink">{{ agentName }}</span>
          <span
            v-if="agentRole"
            class="shrink-0 rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted"
          >
            {{ agentRole }}
          </span>
        </div>
        <span class="truncate font-mono text-tiny text-faint">
          {{ modelLabel }} · {{ taskDisplayId }}
        </span>
      </div>
      <UiBadge v-if="pendingPermission" status="precisa de você" :label="t('liveCanvas.badge.needsYou')" />
    </header>

    <div
      v-if="overview"
      class="flex flex-1 flex-col justify-between bg-surface p-4 text-ink"
    >
      <div class="flex items-center gap-2.5">
        <AgentPortrait :who="agent" :size="28" />
        <div class="min-w-0">
          <p class="truncate text-card-title font-semibold text-ink">{{ agentName }}</p>
          <p v-if="agentRole" class="truncate text-label text-muted">{{ agentRole }}</p>
        </div>
      </div>
      <p class="line-clamp-3 text-body text-muted">{{ overviewSummary }}</p>
      <p class="truncate font-mono text-small text-faint">
        {{ modelLabel }} · {{ progressText ?? t('liveCanvas.badge.idle') }}
      </p>
    </div>

    <template v-else>
      <div
        v-if="pendingPermission"
        class="flex shrink-0 items-center justify-between gap-2 border-b border-line bg-mark-yellow px-3 py-1.5 text-small text-mark-ink"
      >
        <span class="min-w-0 truncate font-mono text-tiny font-semibold" :title="pendingPermission.detail">
          {{ pendingPermission.detail }}
        </span>
        <div class="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            :disabled="busyPermission"
            class="h-6 cursor-pointer rounded-sm bg-mark-ink px-2 text-tiny font-medium text-paper disabled:cursor-not-allowed disabled:opacity-50"
            @click.stop="respondPermission(true)"
          >
            {{ t('liveCanvas.terminal.allow') }}
          </button>
          <button
            type="button"
            :disabled="busyPermission"
            class="h-6 cursor-pointer rounded-sm border border-mark-ink/25 px-2 text-tiny font-medium text-mark-ink disabled:cursor-not-allowed disabled:opacity-50"
            @click.stop="respondPermission(false)"
          >
            {{ t('liveCanvas.terminal.deny') }}
          </button>
        </div>
      </div>

      <div
        ref="scroller"
        class="min-h-0 flex-1 overflow-y-auto bg-term-bg px-3 py-2.5 font-mono text-tiny leading-relaxed text-term-ink"
        @scroll="onScroll"
      >
        <p v-if="rows.length === 0 && progressText === null" class="text-term-muted">
          {{ t('console.empty') }}
        </p>
        <ol class="m-0 flex list-none flex-col gap-1.5 p-0">
          <li v-for="row in rows" :key="row.key">
            <div v-if="row.type === 'prompt'" class="flex gap-1.5 font-semibold">
              <span class="select-none" aria-hidden="true">{{ PROMPT_MARK }}</span>
              <span class="min-w-0 wrap-break-word whitespace-pre-wrap">{{ row.text }}</span>
            </div>
            <div v-else-if="row.type === 'tool'" class="flex gap-1.5">
              <span class="mt-1.5 size-1.5 shrink-0 rounded-full bg-term-ok" aria-hidden="true" />
              <span class="min-w-0 wrap-break-word">
                <b>{{ row.name }}</b><template v-if="row.argument">({{ row.argument }})</template>
              </span>
            </div>
            <div v-else-if="row.type === 'agent'" class="flex gap-1.5">
              <span class="mt-1.5 size-1.5 shrink-0 rounded-full bg-term-ink" aria-hidden="true" />
              <span class="min-w-0 wrap-break-word whitespace-pre-wrap">{{ row.text }}</span>
            </div>
            <div
              v-else-if="row.type === 'result'"
              class="flex gap-1.5 pl-3"
              :class="row.failed ? 'text-term-danger' : 'text-term-muted'"
            >
              <span class="select-none" aria-hidden="true">{{ BRANCH }}</span>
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
            <div v-else-if="row.type === 'diff'" class="pl-6">
              <div
                v-for="(line, index) in row.lines"
                :key="index"
                class="wrap-break-word whitespace-pre-wrap"
                :class="TONE_CLASSES.add"
              >
                {{ line }}
              </div>
            </div>
            <div v-else class="pl-3" :class="NOTE_CLASSES[row.tone]">{{ row.text }}</div>
          </li>
        </ol>
        <p v-if="progressText !== null" class="mt-1.5 text-term-muted" role="status">
          {{ progressText }}
        </p>
      </div>

      <form
        class="flex h-8.5 shrink-0 items-center gap-2 border-t border-term-line bg-[#131316] px-3"
        @submit.prevent="send"
      >
        <span class="select-none font-mono text-small text-term-muted" aria-hidden="true">{{ PROMPT_MARK }}</span>
        <input
          v-model="draft"
          type="text"
          class="min-w-0 flex-1 bg-transparent font-mono text-tiny text-term-ink placeholder:text-term-muted/70 focus:outline-none"
          :aria-label="t('console.talkToPlaceholder', { name: agentName })"
          :placeholder="t('console.talkToPlaceholder', { name: agentName })"
        />
      </form>
    </template>

    <div
      class="absolute right-0 bottom-0 size-3.5 cursor-nwse-resize opacity-0 transition-opacity group-hover:opacity-100"
      aria-hidden="true"
      @pointerdown.stop="emit('resizeStart', $event)"
    >
      <span class="absolute right-1 bottom-1 block size-1.5 border-r border-b border-term-muted" />
    </div>
  </section>
</template>
