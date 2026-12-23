<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Copy } from 'lucide-vue-next'
import UiHandLine from '../../../ui/UiHandLine.vue'
import { useBacklog } from '../../backlog/useBacklog'
import ActivityRun from '../../team/ActivityRun.vue'
import {
  activityRows,
  formatClock,
  summarizeThinking,
  type AgentNameOf,
  type CardTitleOf,
  type CriterionTextOf,
} from '../../team/activitySummary'
import AgentPortrait from '../../team/AgentPortrait.vue'
import CompactToolRows from '../../team/CompactToolRows.vue'
import MarkdownText from '../../team/MarkdownText.vue'
import { useRoster } from '../../team/useRoster'
import type { EphemeralMessage } from './ephemeralApi'
import {
  parseEphemeralActivity,
  type DisplayEphemeralMessage,
  type PendingEphemeralTurn,
} from './ephemeralTurnState'

const TICK_MS = 1000
const STATUS_DOT_CLASSES =
  'absolute -right-0.5 -bottom-0.5 size-2 rounded-full bg-accent motion-reduce:animate-none animate-pulse'
const THINKING_DOT_CLASSES = 'size-2 fill-current motion-reduce:animate-none'
const THINKING_DOT_ANIMATIONS = ['animate-dot-1', 'animate-dot-2', 'animate-dot-3'] as const

const props = defineProps<{
  messages: DisplayEphemeralMessage[]
  pendingTurn?: PendingEphemeralTurn
  providerLabel: string
  model?: string | null
  projectId: number | null
  turnError: string | null
}>()

const emit = defineEmits<{
  quote: [message: EphemeralMessage]
  graph: [message: EphemeralMessage]
}>()

const { t } = useI18n()
const backlog = useBacklog()
const roster = useRoster()
const now = ref(Date.now())
const copiedMsgId = ref<number | null>(null)
let timer: number | undefined
let copiedTimer: ReturnType<typeof setTimeout> | undefined

function stopClock(): void {
  if (timer !== undefined) {
    window.clearInterval(timer)
    timer = undefined
  }
}

watch(
  () => props.pendingTurn?.startedAt,
  (startedAt) => {
    stopClock()
    if (startedAt === undefined) return
    now.value = Date.now()
    timer = window.setInterval(() => {
      now.value = Date.now()
    }, TICK_MS)
  },
  { immediate: true },
)

onUnmounted(() => {
  stopClock()
  clearTimeout(copiedTimer)
})

async function copyMessage(msg: EphemeralMessage): Promise<void> {
  if (!msg.text) return
  await navigator.clipboard.writeText(msg.text)
  copiedMsgId.value = msg.id
  clearTimeout(copiedTimer)
  copiedTimer = setTimeout(() => {
    copiedMsgId.value = null
  }, 1500)
}

function formatMsgTime(ts: number): string {
  if (!ts) return ''
  try {
    const ms = ts < 1e12 ? ts * 1000 : ts
    return new Date(ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  } catch {
    return ''
  }
}

function agentRoleOf(agentId: string): string {
  const found = roster.agents.find(
    (a) => a.id === agentId || a.name.toLowerCase() === agentId.toLowerCase(),
  )
  return found?.role ?? ''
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

const parsedActivities = computed(() => {
  const map = new Map<number, ReturnType<typeof parseEphemeralActivity>>()
  for (const msg of props.messages) {
    if (msg.activity) map.set(msg.id, parseEphemeralActivity(msg.activity))
  }
  return map
})

const pendingAgentName = computed(() => {
  const turn = props.pendingTurn
  if (!turn) return props.providerLabel
  return roster.nameOf(turn.targetAgentId) || turn.targetAgentName || props.providerLabel
})

const pendingAgentRole = computed(() => {
  const turn = props.pendingTurn
  return turn ? agentRoleOf(turn.targetAgentId) : ''
})

const pendingModelMeta = computed(() => {
  const turn = props.pendingTurn
  const model = turn?.model || props.model
  if (model) return `${props.providerLabel} · ${model}`
  return pendingAgentName.value.toLowerCase() === props.providerLabel.toLowerCase()
    ? ''
    : props.providerLabel
})

const liveTools = computed(() => props.pendingTurn?.activity?.tools ?? [])
const liveRows = computed(() =>
  liveTools.value.length > 0
    ? activityRows(liveTools.value, cardTitleOf, agentNameOf, criterionTextOf)
    : [],
)
const liveThinkingPreview = computed(() =>
  props.pendingTurn?.activity?.thinkingText
    ? summarizeThinking(props.pendingTurn.activity.thinkingText, 140) || undefined
    : undefined,
)
const liveStepLabel = computed(() => props.pendingTurn?.activity?.currentStepLabel?.trim() || undefined)

const pendingStatusLabel = computed(() => {
  const turn = props.pendingTurn
  if (!turn) return ''
  if (turn.phase === 'sending') return t('workHub.agentSending')
  const base = liveStepLabel.value ?? t('workHub.agentResponding')
  const clock = formatClock(Math.max(0, now.value - turn.startedAt))
  return liveStepLabel.value ? `${base} · ${clock}` : `${base} ${clock}`
})
</script>

<template>
  <div class="flex w-full flex-col gap-4">
    <template v-for="msg in messages" :key="msg.id">
      <!-- Mensagem do usuário -->
      <div
        v-if="msg.fromAgent === 'user'"
        class="group ml-auto flex max-w-[min(42rem,85%)] flex-col items-end gap-1"
        :data-pending="msg.pending ? 'true' : undefined"
      >
        <div class="flex items-center gap-1.5 text-tiny text-muted">
          <button
            v-if="!msg.pending"
            type="button"
            class="inline-flex size-5 cursor-pointer items-center justify-center rounded-sm text-muted opacity-0 transition-opacity hover:bg-hover hover:text-ink group-hover:opacity-100 focus-visible:opacity-100"
            :title="copiedMsgId === msg.id ? t('common.copied') : t('common.copy')"
            :aria-label="t('common.copy')"
            @click="void copyMessage(msg)"
          >
            <Check v-if="copiedMsgId === msg.id" class="size-3 text-ok" />
            <Copy v-else class="size-3" />
          </button>
          <button
            v-if="!msg.pending"
            type="button"
            class="inline-flex size-5 cursor-pointer items-center justify-center rounded-sm text-muted opacity-0 transition-opacity hover:bg-hover hover:text-ink group-hover:opacity-100 focus-visible:opacity-100"
            :title="t('team.message.quoteMessage')"
            :aria-label="t('team.message.quoteMessage')"
            @click="emit('quote', msg)"
          >
            <svg viewBox="0 0 16 16" class="size-3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M3 6.5h4v4H3zM9 6.5h4v4H9zM7 6.5c0-2 1-3 2-3.5M13 6.5c0-2 1-3 2-3.5" />
            </svg>
          </button>
          <span class="font-semibold text-ink">{{ t('workHub.you') }}</span>
          <span v-if="msg.pending" class="text-accent">{{ t('workHub.messageSending') }}</span>
          <span v-else-if="msg.createdAt" class="tabular-nums">{{ formatMsgTime(msg.createdAt) }}</span>
        </div>
        <div
          :class="[
            'rounded-md bg-surface-2 px-3.5 py-2 text-body text-ink transition-opacity',
            msg.pending ? 'opacity-85' : 'opacity-100',
          ]"
        >
          <MarkdownText :text="msg.text" agent-mentions />
        </div>
      </div>

      <!-- Mensagem do agente -->
      <div v-else class="group flex min-w-0 items-start gap-2">
        <span class="mt-0.5 flex shrink-0" aria-hidden="true">
          <AgentPortrait :who="msg.fromAgent" :size="28" />
        </span>
        <div class="flex min-w-0 flex-1 flex-col gap-1">
          <div class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
            <span class="text-control font-semibold text-ink">{{ roster.nameOf(msg.fromAgent) || msg.fromAgent }}</span>
            <span v-if="agentRoleOf(msg.fromAgent)" class="text-small text-muted">{{ agentRoleOf(msg.fromAgent) }}</span>
            <span v-if="msg.createdAt" class="text-tiny tabular-nums text-faint">{{ formatMsgTime(msg.createdAt) }}</span>
            <button
              type="button"
              class="inline-flex size-5 cursor-pointer items-center justify-center rounded-sm text-muted opacity-0 transition-opacity hover:bg-hover hover:text-ink group-hover:opacity-100 focus-visible:opacity-100"
              :title="copiedMsgId === msg.id ? t('common.copied') : t('common.copy')"
              :aria-label="t('common.copy')"
              @click="void copyMessage(msg)"
            >
              <Check v-if="copiedMsgId === msg.id" class="size-3.5 text-ok" />
              <Copy v-else class="size-3.5" />
            </button>
            <button
              type="button"
              class="inline-flex size-5 cursor-pointer items-center justify-center rounded-sm text-muted opacity-0 transition-opacity hover:bg-hover hover:text-ink group-hover:opacity-100 focus-visible:opacity-100"
              :title="t('team.message.quoteMessage')"
              :aria-label="t('team.message.quoteMessage')"
              @click="emit('quote', msg)"
            >
              <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M3 6.5h4v4H3zM9 6.5h4v4H9zM7 6.5c0-2 1-3 2-3.5M13 6.5c0-2 1-3 2-3.5" />
              </svg>
            </button>
            <button
              v-if="projectId !== null"
              type="button"
              class="inline-flex size-5 cursor-pointer items-center justify-center rounded-sm text-muted opacity-0 transition-opacity hover:bg-hover hover:text-ink group-hover:opacity-100 focus-visible:opacity-100"
              :title="t('team.message.viewGraph')"
              :aria-label="t('team.message.viewGraph')"
              @click="emit('graph', msg)"
            >
              <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="3.5" cy="4" r="1.5" />
                <circle cx="12.5" cy="4" r="1.5" />
                <circle cx="8" cy="12" r="1.5" />
                <path d="M4.8 4.8 7 10.7M11.2 4.8 9 10.7M5 4h6" />
              </svg>
            </button>
          </div>
          <ActivityRun v-if="parsedActivities.get(msg.id)" :activity="parsedActivities.get(msg.id)!" />
          <MarkdownText :text="msg.text" agent-mentions />
        </div>
      </div>
    </template>

    <!-- Estado do agente respondendo em tempo real com comandos/ferramentas executados -->
    <div
      v-if="pendingTurn"
      role="status"
      :aria-label="`${pendingAgentName} · ${pendingStatusLabel}`"
      data-testid="ephemeral-agent-responding"
      class="flex min-w-0 items-start gap-2"
    >
      <span class="relative mt-0.5 flex shrink-0" aria-hidden="true">
        <AgentPortrait :who="pendingTurn.targetAgentId" :size="28" emotion="pensando" animated />
        <span :class="STATUS_DOT_CLASSES" />
      </span>
      <div class="flex min-w-0 flex-1 flex-col gap-1">
        <div class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5 text-caption text-muted">
          <span class="font-semibold text-ink">{{ pendingAgentName }}</span>
          <span v-if="pendingAgentRole" class="text-small text-muted">{{ pendingAgentRole }}</span>
          <time class="text-small tabular-nums text-muted">{{ formatMsgTime(pendingTurn.startedAt) }}</time>
          <span v-if="pendingModelMeta" class="text-small text-muted">· {{ pendingModelMeta }}</span>
        </div>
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
        <span class="flex min-w-0 flex-wrap items-center gap-2 text-caption text-muted">
          <span class="min-w-0 truncate tabular-nums" data-testid="ephemeral-agent-status-label">
            {{ pendingStatusLabel }}
          </span>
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

    <p
      v-if="turnError"
      role="alert"
      class="rounded-md border border-danger/40 bg-danger/10 px-3 py-2 text-caption text-danger whitespace-pre-wrap"
    >
      {{ turnError }}
    </p>
  </div>
</template>
