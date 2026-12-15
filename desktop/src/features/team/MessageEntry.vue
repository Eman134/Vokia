<script lang="ts">
const TIME_FORMAT_CACHE = new Map<string, Intl.DateTimeFormat>()

function timeFormatterFor(locale: string): Intl.DateTimeFormat {
  let formatter = TIME_FORMAT_CACHE.get(locale)
  if (!formatter) {
    formatter = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' })
    TIME_FORMAT_CACHE.set(locale, formatter)
  }
  return formatter
}
</script>

<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { agentName, DEFAULT_RECIPIENT } from './agents'
import { errorSummary } from './errorSummary'
import { isBetweenAgents, type FeedEntry } from './timeline'
import { useRoster } from './useRoster'
import { useTemporaryOverrides } from '../providers/useTemporaryOverrides'
import TemporaryOverrideBadge from '../agents/TemporaryOverrideBadge.vue'
import InvalidModelModal from '../agents/InvalidModelModal.vue'
import { useNavigation } from '../../shell/useNavigation'
import type { AgentProfile } from './teamApi'
import type { Speaker, VokiaTaskResult } from './events'
import { permissionResultRow } from './permissionSummary'
import ActivityRow from './ActivityRow.vue'
import ActivityRun from './ActivityRun.vue'
import TurnPlanCard from './TurnPlanCard.vue'
import WorkStepsAccordion from './WorkStepsAccordion.vue'
import { statusOfTurnPlan, useTurnPlans } from './useTurnPlans'
import {
  continuationRow,
  protocolMessageRow,
  splitVokiaConfirmations,
  taskResultRow,
  taskStartedRow,
  type ActivityRowModel,
} from './activitySummary'
import InlineDecisionCard from './InlineDecisionCard.vue'
import { extractChannelInvites, extractInlineDecisions } from './inlineDecision'
import { useChannels } from '../channels/useChannels'
import { useFeed } from './useFeed'
import MarkdownText from './MarkdownText.vue'
import { formatCostUsd, formatUsageModel, tokenSplit } from './messageUsageFormat'
import { formatMessageRef } from './messageRef'
import TokenUsageChart from './TokenUsageChart.vue'
import { extractAttachments } from '../attachments/attachmentBlock'
import { extractAgentVisualPreviews } from '../attachments/visualPreviews'
import AttachmentPreviewList from '../attachments/AttachmentPreviewList.vue'
import { extractConnectorCards } from '../mcp/connectorCardBlock'
import ConnectorMessageCard from '../mcp/ConnectorMessageCard.vue'
import AgentPortrait from './AgentPortrait.vue'
import UsageLimitFailedNotice from './UsageLimitFailedNotice.vue'
import { PORTRAIT_SIZES } from './portraitArt'
import UserAvatar from '../profile/UserAvatar.vue'
import { useUserProfile } from '../profile/useUserProfile'
import { useBacklog } from '../backlog/useBacklog'
import { runTitleOf } from '../backlog/runPrompt'
import { useProjects } from '../projects/useProjects'
import { useRequests } from './useRequests'
import ContextGraphModal from '../memory/ContextGraphModal.vue'
import TurnCheckpointAction from './TurnCheckpointAction.vue'
import UiButton from '../../ui/UiButton.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { USER_BUBBLE_CLASSES } from '../../ui/handDrawn'
import { DEFAULT_JITTER, sketchArrow } from '../../ui/sketch/sketchPath'

const props = defineProps<{ entry: FeedEntry }>()

const { t, locale } = useI18n()
const roster = useRoster()
const navigation = useNavigation()
const invalidModelModalOpen = ref(false)

function isInvalidModelError(msg: string): boolean {
  const lower = msg.toLowerCase()
  return lower.includes('invalid model selection') || lower.includes('is not recognized as a known model')
}

function invalidModelAgentId(msg: string): string | undefined {
  const match = /\[agent:([^\]]+)\]/i.exec(msg)
  return match?.[1]?.trim() || undefined
}
const overrides = useTemporaryOverrides()
const userProfile = useUserProfile()
const backlog = useBacklog()
const turnPlans = useTurnPlans()
const projects = useProjects()
const requests = useRequests()
const graphModalOpen = ref(false)
const copiedRef = ref(false)
const messageRefId = computed(() =>
  'time' in props.entry ? formatMessageRef(props.entry) : '',
)

async function copyMessageRef(): Promise<void> {
  await navigator.clipboard.writeText(messageRefId.value)
  copiedRef.value = true
  setTimeout(() => {
    copiedRef.value = false
  }, 1500)
}

const hasExchangeDetails = computed(() => {
  if (props.entry.type !== 'message') return false
  if (messagePlan.value) return true
  const act = props.entry.activity
  if (!act) return false
  return Boolean(act.thinkingText?.trim()) || act.tools.length > 0
})

function quoteMessage(): void {
  if (props.entry.type !== 'message') return
  const author = isBetweenAgents(props.entry)
    ? `${speakerName(props.entry.from)} → ${speakerName(props.entry.to)}`
    : speakerName(props.entry.from)
  requests.requestQuote({
    author,
    text: props.entry.text,
    itemId: props.entry.itemId,
  })
}

const messagePlan = computed(() => {
  if (props.entry.type !== 'message' || props.entry.from === 'user') return undefined
  const plan = props.entry.activity?.plan
  return plan && plan.steps.length > 0 ? plan : undefined
})
const messagePlanStatus = computed(() => {
  const plan = messagePlan.value
  if (!plan || props.entry.type !== 'message') return 'completed' as const
  return statusOfTurnPlan(plan, {
    active: false,
    replaced: turnPlans.isMessagePlanReplaced(props.entry),
  })
})

const userContent = computed(() => extractAttachments(props.entry.type === 'message' ? props.entry.text : ''))
const errorText = computed(() => errorSummary(props.entry.type === 'message' ? props.entry.text : ''))
const agentUsage = computed(() =>
  props.entry.type === 'message' && props.entry.from !== 'user' ? props.entry.usage : undefined,
)
const usageModel = computed(() => formatUsageModel(agentUsage.value))
const usageCost = computed(() => formatCostUsd(agentUsage.value?.costUsd))
const usageSplit = computed(() => tokenSplit(agentUsage.value))

const runCard = computed(() => {
  const { entry } = props
  if (entry.type !== 'message' || entry.from !== 'user') return null
  const { text } = userContent.value
  const title = runTitleOf(text)
  return title === undefined ? null : taskStartedRow(title)
})

const protocolRow = computed(() => {
  const { entry } = props
  if (entry.type !== 'message') return null
  const row = protocolMessageRow(entry.text)
  if (row?.id === 'protocol-plan-ready' && entry.itemId && row.chip) {
    const item = backlog.items.find((candidate) => candidate.id === entry.itemId)
    const cardTitle = item?.title?.trim()
    const shortId = entry.itemId.match(/^(\d{2,4})-/)?.[1] ?? entry.itemId
    const label = cardTitle
      ? cardTitle.startsWith(shortId)
        ? cardTitle
        : `${shortId} · ${cardTitle}`
      : `${shortId} · ${row.chip.label}`
    return { ...row, chip: { ...row.chip, label, title: '' } }
  }
  return row
})

const confirmations = computed(() =>
  props.entry.type === 'message' && props.entry.from !== 'user'
    ? splitVokiaConfirmations(props.entry.text)
    : { rows: [], rest: '' },
)
const channelsStore = useChannels()
const feedStore = useFeed()
const dismissedInvites = ref<Record<string, boolean>>({})
const agentContent = computed(() => extractAttachments(confirmations.value.rest))
const agentConnectorSplit = computed(() => extractConnectorCards(agentContent.value.text))
const agentDecisions = computed(() => extractInlineDecisions(agentConnectorSplit.value.text))
const agentInviteSplit = computed(() => extractChannelInvites(agentDecisions.value.cleanText))
const agentParsed = computed(() => ({
  cleanText: agentInviteSplit.value.cleanText,
  decisions: agentDecisions.value.decisions,
  connectorCards: agentConnectorSplit.value.cards,
}))
const activeChannelForEntry = computed(() => {
  const entry = props.entry
  if (entry.type !== 'message' || typeof entry.channelId !== 'number' || entry.channelId <= 0) {
    return null
  }
  return channelsStore.channels.find((c) => c.id === entry.channelId) ?? null
})
const pendingChannelInvites = computed(() => {
  const channel = activeChannelForEntry.value
  if (!channel) return []
  return agentInviteSplit.value.invites.filter(
    (id) => !dismissedInvites.value[id] && !channel.members.includes(id) && roster.profileOf(id) !== undefined,
  )
})
async function acceptChannelInvite(agentId: string): Promise<void> {
  const channel = activeChannelForEntry.value
  if (!channel) return
  dismissedInvites.value = { ...dismissedInvites.value, [agentId]: true }
  await channelsStore.update(channel.id, channel.name, [...channel.members, agentId])
  feedStore.notify(t('team.channelInvite.added', { name: roster.nameOf(agentId), channel: channel.name }))
}
const agentVisualPreviews = computed(() =>
  props.entry.type === 'message' && props.entry.from !== 'user'
    ? extractAgentVisualPreviews(
        agentParsed.value.cleanText,
        props.entry.activity?.tools,
        projects.selected?.path,
        agentContent.value.attachments,
      )
    : [],
)

const AVATAR_SIZE = PORTRAIT_SIZES.stack
const META_AVATAR_SIZE = PORTRAIT_SIZES.stack
const USAGE_REVEAL_CLASSES =
  'flex items-center gap-2 opacity-0 transition-opacity duration-150 group-hover:opacity-100 focus-within:opacity-100 motion-reduce:transition-none'

const timeFormat = computed(() => timeFormatterFor(locale.value))
const ERROR_ICON_PATH = 'M8 2a6 6 0 1 0 0 12A6 6 0 0 0 8 2z M8 5v3.5M8 10.8v.4'
const ICON_SIZE = 16
const EXCHANGE_ARROW_WIDTH = 40
const EXCHANGE_ARROW_HEIGHT = 14
const EXCHANGE_ARROW_MARGIN = 2
const EXCHANGE_ARROW_SEED = 9
const EXCHANGE_ARROW_STROKE = 1.4
const EXCHANGE_ARROW_PATH = sketchArrow(
  EXCHANGE_ARROW_MARGIN,
  EXCHANGE_ARROW_HEIGHT / 2,
  EXCHANGE_ARROW_WIDTH - EXCHANGE_ARROW_MARGIN,
  EXCHANGE_ARROW_HEIGHT / 2,
  EXCHANGE_ARROW_SEED,
  DEFAULT_JITTER,
)
const EXCHANGE_TEXT_CLASSES = 'max-w-full sm:max-w-xl text-left text-caption text-ink'
const EXCHANGE_BUBBLE_CLASSES = 'w-fit max-w-full sm:max-w-xl rounded-md border border-line bg-surface-2/60 px-2.5 py-1 text-left text-caption text-ink'
// Caps line length on wide monitors now that the feed spans the whole panel.
const USER_BUBBLE_MAX_WIDTH_CLASSES = 'max-w-[85%] md:max-w-xl lg:max-w-2xl'
const USER_TEXT_CLASSES = `w-fit ${USER_BUBBLE_MAX_WIDTH_CLASSES} wrap-break-word px-2.5 py-1 text-caption leading-snug`
const ERROR_SCRIBBLE_CLASSES = 'pointer-events-none absolute inset-x-0 -bottom-1.5 h-2 w-full text-danger/70'
const AUTHOR_CLASSES = 'text-control font-semibold text-ink'
// Só os blocos de texto ficam na largura de leitura; código, diff e tabela usam a coluna inteira.
const READING_WIDTH_CLASSES =
  '[&>blockquote]:max-w-[80ch] [&>h3]:max-w-[80ch] [&>h4]:max-w-[80ch] [&>ol]:max-w-[80ch] [&>p]:max-w-[80ch] [&>ul]:max-w-[80ch]'

function taskResultLine(entry: VokiaTaskResult): ActivityRowModel {
  return taskResultRow(`task-result-${entry.time}`, entry.objective, entry.concluded, taskResultDetail(entry))
}

function taskResultDetail(entry: VokiaTaskResult): string {
  const turns = t('team.message.turnsCount', { count: entry.turns })
  const agents = entry.agents.map(agentName).join(', ')
  return [turns, agents, timeFormat.value.format(entry.time)].filter(Boolean).join(' · ')
}

function speakerName(speaker: Speaker): string {
  return speaker === 'user' ? userProfile.displayName : agentName(speaker)
}

function profile(speaker: Speaker): AgentProfile | undefined {
  return roster.profileOf(speaker)
}

function formatExchangeText(raw: string): string {
  const { text } = extractAttachments(raw)
  if (text.includes('\n- ') || text.includes('\n1. ') || text.includes('\n### ')) {
    return text
  }
  return text
    .replace(/\s+(IMPORTANTE:|ATENÇÃO:|NOTA:)\s*/g, '\n\n**$1** ')
    .replace(/\s+(Lote\s+\d+[^:]*:)\s*/g, '\n\n**$1**\n')
    .replace(/\s+\((\d+)\)\s+/g, '\n$1. ')
    .trim()
}

const exchangeExpanded = ref(false)
const exchangeBodyRef = ref<HTMLElement | null>(null)
const exchangeOverflowing = ref(false)

function measureExchangeOverflow(): void {
  if (exchangeExpanded.value) return
  const el = exchangeBodyRef.value
  exchangeOverflowing.value = el ? el.scrollHeight > el.clientHeight + 2 : false
}

let exchangeResizeObserver: ResizeObserver | null = null
function attachExchangeObserver(el: HTMLElement): void {
  if (typeof ResizeObserver === 'undefined') return
  if (!exchangeResizeObserver) {
    exchangeResizeObserver = new ResizeObserver(measureExchangeOverflow)
  }
  exchangeResizeObserver.observe(el)
}
onMounted(() => {
  if (exchangeBodyRef.value) {
    void nextTick(measureExchangeOverflow)
    attachExchangeObserver(exchangeBodyRef.value)
  }
})
onUnmounted(() => {
  exchangeResizeObserver?.disconnect()
  exchangeResizeObserver = null
})
watch(
  () => (props.entry.type === 'message' && isBetweenAgents(props.entry) ? props.entry.text : ''),
  (text) => {
    if (text) void nextTick(measureExchangeOverflow)
  },
)
watch(exchangeBodyRef, (el, prev) => {
  if (prev) exchangeResizeObserver?.unobserve(prev)
  if (el) {
    attachExchangeObserver(el)
    void nextTick(measureExchangeOverflow)
  }
})

function exchangeBadge(text: string): string {
  const lower = text.trimStart().toLowerCase()
  if (lower.startsWith('triagem')) return t('team.message.badgeTriage')
  if (lower.startsWith('implemente o lote') || lower.startsWith('lote ')) return t('team.message.badgeStep')
  if (lower.startsWith('pedido de plano')) return t('team.message.badgePlan')
  if (lower.startsWith('pedido de implementação')) return t('team.message.badgeImplementation')
  if (lower.startsWith('pedido de revisão') || lower.startsWith('revis')) return t('team.message.badgeReview')
  return t('team.message.badgeDelegation')
}

function exchangeHeadline(text: string): string {
  const firstLine = text.trim().split('\n')[0] ?? ''
  return firstLine.replace(/^#+\s*/, '').trim()
}

const graphModalProjectId = computed(() =>
  props.entry.type === 'message' ? (props.entry.projectId ?? projects.selected?.id) : projects.selected?.id,
)

const graphModalQuery = computed(() => {
  if (props.entry.type !== 'message') return ''
  if (props.entry.itemId) return props.entry.itemId
  const words = props.entry.text
    .replace(/[^\p{L}\p{N}_./-]+/gu, ' ')
    .trim()
    .split(/\s+/)
    .filter((w) => w.length >= 4)
    .slice(0, 5)
  return words.join(' ')
})

const graphModalMeta = computed(() => {
  if (props.entry.type !== 'message') return ''
  const parts = [`${speakerName(props.entry.from)} → ${speakerName(props.entry.to)}`]
  if (props.entry.itemId) parts.push(props.entry.itemId)
  if (usageModel.value) parts.push(usageModel.value)
  if (usageCost.value) parts.push(usageCost.value)
  return parts.join(' · ')
})
</script>

<template>
  <div v-if="entry.type === 'message' && entry.from === 'user'" class="group flex min-w-0 flex-row-reverse items-start gap-1.5">
    <div class="mt-0.5 shrink-0">
      <UserAvatar :size="AVATAR_SIZE" :title="userProfile.displayName" />
    </div>
    <div class="flex min-w-0 flex-1 flex-col items-end gap-0.5">
      <div class="flex flex-wrap items-center justify-end gap-2">
        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-1 rounded-sm px-1 py-0.5 font-mono text-[10px] text-muted opacity-0 transition-opacity hover:text-accent focus-visible:opacity-100 group-hover:opacity-100"
          :title="copiedRef ? t('team.message.copiedId') : t('team.message.copyId', { id: messageRefId })"
          :aria-label="t('team.message.copyId', { id: messageRefId })"
          data-testid="message-copy-id-btn"
          @click.stop="void copyMessageRef()"
        >
          <span>{{ copiedRef ? '✓' : messageRefId }}</span>
        </button>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center justify-center rounded-sm p-0.5 text-muted opacity-0 transition-opacity hover:text-accent focus-visible:opacity-100 group-hover:opacity-100"
          :title="t('team.message.quoteMessage')"
          :aria-label="t('team.message.quoteMessage')"
          data-testid="message-quote-btn"
          @click.stop="quoteMessage()"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M3 6.5h4v4H3zM9 6.5h4v4H9zM7 6.5c0-2 1-3 2-3.5M13 6.5c0-2 1-3 2-3.5" />
          </svg>
        </button>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center justify-center rounded-sm p-0.5 text-muted opacity-0 transition-opacity hover:text-accent focus-visible:opacity-100 group-hover:opacity-100"
          :title="t('team.message.viewGraph')"
          :aria-label="t('team.message.viewGraph')"
          data-testid="message-graph-btn"
          @click.stop="graphModalOpen = true"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="3.5" cy="4" r="1.5" />
            <circle cx="12.5" cy="4" r="1.5" />
            <circle cx="8" cy="12" r="1.5" />
            <path d="M4.8 4.8 7 10.7M11.2 4.8 9 10.7M5 4h6" />
          </svg>
        </button>
        <span class="text-control font-semibold text-ink">{{ speakerName(entry.from) }}</span>
        <span v-if="entry.to !== DEFAULT_RECIPIENT" class="text-small text-muted">
          → {{ speakerName(entry.to) }}
        </span>
        <time class="text-small tabular-nums text-muted">{{ timeFormat.format(entry.time) }}</time>
      </div>
      <ul v-if="runCard" class="flex min-w-0 max-w-full flex-col gap-1 text-caption text-muted" data-testid="task-started">
        <ActivityRow :row="runCard" />
      </ul>
      <ul v-else-if="protocolRow" class="flex min-w-0 max-w-full flex-row items-center gap-1.5 text-caption text-muted">
        <ActivityRow :row="protocolRow" class="min-w-0" />
        <button
          v-if="protocolRow.id === 'protocol-plan-ready' && entry.type === 'message' && entry.itemId"
          type="button"
          class="inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted hover:bg-surface-2 hover:text-ink"
          :title="t('team.message.viewArtifact')"
          :aria-label="t('team.message.viewArtifact')"
          @click="backlog.open(entry.itemId)"
        >
          <svg viewBox="0 0 20 20" class="size-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M5.5 3.5h6.2l3.8 3.8v9.2a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-12a1 1 0 0 1 1-1Z" />
            <path d="M11.5 3.5v3.8h4" />
            <path d="m8 13.5 4.2-4.2 1.3 1.3-4.2 4.2-1.6.3.3-1.6Z" />
          </svg>
        </button>
      </ul>
      <div
        v-else-if="userContent.text !== '' || userContent.attachments.length === 0"
        :class="[USER_TEXT_CLASSES, USER_BUBBLE_CLASSES]"
      >
        <MarkdownText :text="userContent.text" agent-mentions />
      </div>
      <AttachmentPreviewList
        v-if="userContent.attachments.length > 0"
        :attachments="userContent.attachments"
        align="end"
        data-testid="message-attachments"
      />
    </div>
  </div>
  <div
    v-else-if="entry.type === 'message' && isBetweenAgents(entry)"
    class="group flex min-w-0 flex-col items-center gap-1.5 text-center"
    data-testid="agent-exchange"
  >
    <div class="inline-flex max-w-full flex-col items-center gap-1.5">
      <div class="flex min-w-0 flex-wrap items-center justify-center gap-x-2 gap-y-1">
        <span class="flex shrink-0 items-center gap-1.5 text-caption font-semibold text-ink">
          <AgentPortrait :who="entry.from" :size="META_AVATAR_SIZE" />
          {{ speakerName(entry.from) }}
          <TemporaryOverrideBadge
            v-if="entry.from !== 'user' && agentUsage?.isFallback"
            :override="overrides.byAgent(entry.from) ?? {
              cli: agentUsage.provider ?? '',
              model: agentUsage.model ?? '',
              originalCli: '',
              originalModel: '',
              reason: 'usage-limit',
            }"
            :restoring="Boolean(overrides.restoring[entry.from])"
            @restore="overrides.restore(entry.from)"
          />
        </span>
        <svg
          class="shrink-0 text-muted"
          :width="EXCHANGE_ARROW_WIDTH"
          :height="EXCHANGE_ARROW_HEIGHT"
          :viewBox="`0 0 ${EXCHANGE_ARROW_WIDTH} ${EXCHANGE_ARROW_HEIGHT}`"
          fill="none"
          stroke="currentColor"
          aria-hidden="true"
        >
          <path :d="EXCHANGE_ARROW_PATH" :stroke-width="EXCHANGE_ARROW_STROKE" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
        <span class="flex shrink-0 items-center gap-1.5 text-caption font-semibold text-ink">
          <AgentPortrait :who="entry.to" :size="META_AVATAR_SIZE" />
          {{ speakerName(entry.to) }}
        </span>
        <time class="text-small tabular-nums text-muted">{{ timeFormat.format(entry.time) }}</time>
        <span v-if="usageModel" data-testid="message-usage" class="text-small text-muted">· {{ usageModel }}</span>
        <span
          v-if="usageCost || usageSplit"
          data-testid="message-usage-detail"
          :class="USAGE_REVEAL_CLASSES"
        >
          <span v-if="usageCost" class="tabular-nums text-small text-muted">· {{ usageCost }}</span>
          <TokenUsageChart :usage="entry.usage" />
        </span>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center justify-center rounded-sm p-0.5 text-muted opacity-0 transition-opacity hover:text-accent focus-visible:opacity-100 group-hover:opacity-100"
          :title="t('team.message.quoteDelegation')"
          :aria-label="t('team.message.quoteDelegation')"
          data-testid="message-quote-btn"
          @click.stop="quoteMessage()"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M3 6.5h4v4H3zM9 6.5h4v4H9zM7 6.5c0-2 1-3 2-3.5M13 6.5c0-2 1-3 2-3.5" />
          </svg>
        </button>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center justify-center rounded-sm p-0.5 text-muted opacity-0 transition-opacity hover:text-accent focus-visible:opacity-100 group-hover:opacity-100"
          :title="t('team.message.viewGraph')"
          :aria-label="t('team.message.viewGraph')"
          data-testid="message-graph-btn"
          @click.stop="graphModalOpen = true"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="3.5" cy="4" r="1.5" />
            <circle cx="12.5" cy="4" r="1.5" />
            <circle cx="8" cy="12" r="1.5" />
            <path d="M4.8 4.8 7 10.7M11.2 4.8 9 10.7M5 4h6" />
          </svg>
        </button>
        <TurnCheckpointAction
          v-if="entry.itemId && entry.projectId"
          :project-id="entry.projectId"
          :card-id="entry.itemId"
          :message-time="entry.time"
        />
      </div>
      <ul v-if="protocolRow" :class="[EXCHANGE_TEXT_CLASSES, 'flex min-w-0 flex-col']">
        <ActivityRow :row="protocolRow" />
      </ul>
      <div v-else :class="EXCHANGE_BUBBLE_CLASSES">
        <div class="mb-1 flex flex-wrap items-center gap-1.5 text-tiny">
          <span class="rounded-sm bg-surface px-1.5 py-0.5 font-semibold text-ink">{{ exchangeBadge(entry.text) }}</span>
          <span v-if="entry.itemId" class="rounded-sm bg-surface px-1.5 py-0.5 font-mono font-semibold text-muted">{{ entry.itemId }}</span>
          <span class="min-w-0 flex-1 truncate font-medium text-ink">{{ exchangeHeadline(entry.text) }}</span>
          <button
            v-if="exchangeOverflowing || exchangeExpanded"
            type="button"
            class="shrink-0 cursor-pointer text-tiny font-medium text-accent hover:underline"
            @click.stop="exchangeExpanded = !exchangeExpanded"
          >
            {{ t(exchangeExpanded ? 'team.message.collapse' : 'team.message.expand') }}
          </button>
        </div>
        <div
          ref="exchangeBodyRef"
          :class="
            exchangeExpanded
              ? 'mt-1.5 max-h-80 overflow-y-auto border-t border-line/60 pt-2 pr-1 wrap-break-word text-ink/90'
              : 'relative wrap-break-word text-muted'
          "
          :style="!exchangeExpanded ? { maxHeight: '4.5rem', overflow: 'hidden' } : undefined"
        >
          <MarkdownText :text="formatExchangeText(entry.text)" agent-mentions class="text-caption! leading-relaxed" />
          <div
            v-if="!exchangeExpanded && exchangeOverflowing"
            aria-hidden="true"
            class="pointer-events-none absolute inset-x-0 bottom-0 h-5 bg-gradient-to-t from-surface-2/90 to-transparent"
          />
        </div>
      </div>
    </div>
    <div v-if="hasExchangeDetails" class="flex w-full flex-col gap-1 text-left">
      <div class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
        <span class="flex items-center gap-1.5 text-caption font-semibold text-ink">
          <AgentPortrait :who="entry.from" :size="META_AVATAR_SIZE" />
          {{ speakerName(entry.from) }}
        </span>
        <span v-if="profile(entry.from)?.role" class="text-small text-muted">
          {{ profile(entry.from)?.role }}
        </span>
        <TemporaryOverrideBadge
          v-if="entry.from !== 'user' && agentUsage?.isFallback"
          :override="overrides.byAgent(entry.from) ?? {
            cli: agentUsage.provider ?? '',
            model: agentUsage.model ?? '',
            originalCli: '',
            originalModel: '',
            reason: 'usage-limit',
          }"
          :restoring="Boolean(overrides.restoring[entry.from])"
          @restore="overrides.restore(entry.from)"
        />
        <time class="text-small tabular-nums text-muted">{{ timeFormat.format(entry.time) }}</time>
        <span v-if="usageModel" data-testid="message-usage" class="text-small text-muted">· {{ usageModel }}</span>
        <span
          v-if="usageCost || usageSplit"
          data-testid="message-usage-detail"
          :class="USAGE_REVEAL_CLASSES"
        >
          <span v-if="usageCost" class="tabular-nums text-small text-muted">· {{ usageCost }}</span>
          <TokenUsageChart :usage="entry.usage" />
        </span>
      </div>
      <TurnPlanCard v-if="messagePlan" :plan="messagePlan" :status="messagePlanStatus" />
      <ActivityRun v-if="entry.activity" :activity="entry.activity" />
      <WorkStepsAccordion
        v-if="entry.from !== 'user'"
        :project-id="entry.projectId"
        :agent="entry.from"
        :card-id="entry.itemId"
        :activity="entry.activity"
        :provider="entry.usage?.provider"
        :is-fallback="entry.usage?.isFallback"
        :message-time="entry.time"
      />
    </div>
  </div>
  <div v-else-if="entry.type === 'message'" class="group flex min-w-0 items-start gap-1.5">
    <span class="mt-0.5 flex shrink-0" aria-hidden="true">
      <AgentPortrait :who="entry.from" :size="AVATAR_SIZE" />
    </span>
    <div class="flex min-w-0 flex-1 flex-col gap-0.5">
      <div class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
        <span :class="AUTHOR_CLASSES">{{ speakerName(entry.from) }}</span>
        <span
          v-if="profile(entry.from)?.role"
          class="text-small text-muted"
        >
          {{ profile(entry.from)?.role }}
        </span>
        <TemporaryOverrideBadge
          v-if="entry.from !== 'user' && agentUsage?.isFallback"
          :override="overrides.byAgent(entry.from) ?? {
            cli: agentUsage.provider ?? '',
            model: agentUsage.model ?? '',
            originalCli: '',
            originalModel: '',
            reason: 'usage-limit',
          }"
          :restoring="Boolean(overrides.restoring[entry.from])"
          @restore="overrides.restore(entry.from)"
        />
        <time class="text-small tabular-nums text-muted">{{ timeFormat.format(entry.time) }}</time>
        <span v-if="usageModel" data-testid="message-usage" class="text-small text-muted">· {{ usageModel }}</span>
        <span
          v-if="usageCost || usageSplit"
          data-testid="message-usage-detail"
          :class="USAGE_REVEAL_CLASSES"
        >
          <span v-if="usageCost" class="tabular-nums text-small text-muted">· {{ usageCost }}</span>
          <TokenUsageChart :usage="entry.usage" />
        </span>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-1 rounded-sm px-1 py-0.5 font-mono text-[10px] text-muted opacity-0 transition-opacity hover:text-accent focus-visible:opacity-100 group-hover:opacity-100"
          :title="copiedRef ? t('team.message.copiedId') : t('team.message.copyId', { id: messageRefId })"
          :aria-label="t('team.message.copyId', { id: messageRefId })"
          data-testid="message-copy-id-btn"
          @click.stop="void copyMessageRef()"
        >
          <span>{{ copiedRef ? '✓' : messageRefId }}</span>
        </button>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center justify-center rounded-sm p-0.5 text-muted opacity-0 transition-opacity hover:text-accent focus-visible:opacity-100 group-hover:opacity-100"
          :title="t('team.message.quoteMessage')"
          :aria-label="t('team.message.quoteMessage')"
          data-testid="message-quote-btn"
          @click.stop="quoteMessage()"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M3 6.5h4v4H3zM9 6.5h4v4H9zM7 6.5c0-2 1-3 2-3.5M13 6.5c0-2 1-3 2-3.5" />
          </svg>
        </button>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center justify-center rounded-sm p-0.5 text-muted opacity-0 transition-opacity hover:text-accent focus-visible:opacity-100 group-hover:opacity-100"
          :title="t('team.message.viewGraph')"
          :aria-label="t('team.message.viewGraph')"
          data-testid="message-graph-btn"
          @click.stop="graphModalOpen = true"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="3.5" cy="4" r="1.5" />
            <circle cx="12.5" cy="4" r="1.5" />
            <circle cx="8" cy="12" r="1.5" />
            <path d="M4.8 4.8 7 10.7M11.2 4.8 9 10.7M5 4h6" />
          </svg>
        </button>
        <TurnCheckpointAction
          v-if="entry.itemId && entry.projectId"
          :project-id="entry.projectId"
          :card-id="entry.itemId"
          :message-time="entry.time"
        />
      </div>
      <TurnPlanCard v-if="messagePlan" :plan="messagePlan" :status="messagePlanStatus" class="my-1" />
      <ActivityRun v-if="entry.activity" :activity="entry.activity" />
      <WorkStepsAccordion
        v-if="entry.from !== 'user' && (entry.activity || entry.usage?.isFallback)"
        :project-id="entry.projectId"
        :agent="entry.from"
        :card-id="entry.itemId"
        :activity="entry.activity"
        :provider="entry.usage?.provider"
        :is-fallback="entry.usage?.isFallback"
        :message-time="entry.time"
      />
      <div
        v-if="entry.from !== 'user' && (entry.isError || entry.text === 'Limite esgotado')"
        class="flex flex-col gap-1"
        data-testid="agent-error-message"
      >
        <div class="flex items-center gap-2 text-danger">
          <UiIcon class="shrink-0" :path="ERROR_ICON_PATH" :size="ICON_SIZE" />
          <span class="relative wrap-break-word">
            {{ errorText.title }}
            <UiHandLine variant="scribble" :class="ERROR_SCRIBBLE_CLASSES" />
          </span>
        </div>
        <details v-if="errorText.detail !== ''" class="text-tiny text-muted" data-testid="agent-error-details">
          <summary class="cursor-pointer select-none hover:text-ink">{{ t('team.message.viewTechnicalDetail') }}</summary>
          <p class="mt-1 max-h-48 overflow-auto whitespace-pre-wrap wrap-break-word font-mono opacity-85">{{ errorText.detail }}</p>
        </details>
      </div>
      <ul v-else-if="protocolRow" class="flex min-w-0 flex-row items-center gap-1.5 text-caption text-muted">
        <ActivityRow :row="protocolRow" class="min-w-0" />
        <button
          v-if="protocolRow.id === 'protocol-plan-ready' && entry.type === 'message' && entry.itemId"
          type="button"
          class="inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-md text-muted hover:bg-surface-2 hover:text-ink"
          :title="t('team.message.viewArtifact')"
          :aria-label="t('team.message.viewArtifact')"
          @click="backlog.open(entry.itemId)"
        >
          <svg viewBox="0 0 20 20" class="size-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M5.5 3.5h6.2l3.8 3.8v9.2a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-12a1 1 0 0 1 1-1Z" />
            <path d="M11.5 3.5v3.8h4" />
            <path d="m8 13.5 4.2-4.2 1.3 1.3-4.2 4.2-1.6.3.3-1.6Z" />
          </svg>
        </button>
      </ul>
      <template v-else>
        <ul v-if="confirmations.rows.length > 0" class="flex min-w-0 flex-col gap-1 text-caption text-muted" data-testid="vokia-confirmations">
          <ActivityRow v-for="row in confirmations.rows" :key="row.id" :row="row" />
        </ul>
        <MarkdownText v-if="agentParsed.cleanText !== ''" :class="READING_WIDTH_CLASSES" :text="agentParsed.cleanText" agent-mentions />
        <ConnectorMessageCard
          v-for="connector in agentParsed.connectorCards"
          :key="connector.id"
          :card="connector"
        />
        <InlineDecisionCard
          v-for="(dec, decIdx) in agentParsed.decisions"
          :key="decIdx"
          :decision="dec"
          :agent="entry.from"
          :item-id="entry.itemId"
        />
        <div
          v-if="pendingChannelInvites.length > 0"
          class="flex flex-wrap items-center gap-1.5 pt-1"
          data-testid="channel-invite-actions"
        >
          <template v-for="inviteId in pendingChannelInvites" :key="inviteId">
            <UiButton variant="primary" size="sm" @press="acceptChannelInvite(inviteId)">
              + {{ t('team.channelInvite.addAgent', { name: roster.nameOf(inviteId) }) }}
            </UiButton>
            <UiButton
              variant="quiet"
              size="sm"
              @press="dismissedInvites = { ...dismissedInvites, [inviteId]: true }"
            >
              {{ t('team.channelInvite.dismiss') }}
            </UiButton>
          </template>
        </div>
        <AttachmentPreviewList
          v-if="agentContent.attachments.length > 0"
          :attachments="agentContent.attachments"
          class="mt-1"
        />
        <AttachmentPreviewList
          v-if="agentVisualPreviews.length > 0"
          :attachments="agentVisualPreviews"
          compact
          class="mt-1"
          data-testid="agent-visual-previews"
        />
      </template>
      <UiButton
        v-if="entry.requestProposal"
        class="self-start"
        variant="quiet"
        size="sm"
        :disabled="entry.projectId === null || backlog.proposalCreated(entry)"
        @press="backlog.createFromProposal(entry)"
      >
        {{ t('team.message.turnIntoRequest') }}
      </UiButton>
    </div>
  </div>
  <div
    v-else-if="entry.type === 'error' && isInvalidModelError(entry.message)"
    class="flex flex-col gap-2.5 rounded-md border border-warn/40 bg-surface p-3.5 text-caption text-ink shadow-paper"
    data-testid="invalid-model-decision"
  >
    <div class="flex flex-wrap items-center gap-2">
      <span class="rounded-sm bg-warn-soft px-1.5 py-0.5 text-tiny font-semibold text-warn-text">
        {{ $t('invalidModel.decisionBadge', 'Decisão') }}
      </span>
      <p class="font-semibold text-ink">
        {{
          invalidModelAgentId(entry.message)
            ? t('team.message.invalidModelFor', { name: roster.nameOf(invalidModelAgentId(entry.message)!) })
            : $t('invalidModel.bannerTitle', 'O modelo selecionado é inválido para este provedor.')
        }}
      </p>
    </div>
    <p class="text-caption text-muted">
      {{ $t('invalidModel.decisionHint', 'O modelo configurado não foi aceito pelo provedor. Selecione o próximo modelo válido para corrigir e abrir a página do agente.') }}
    </p>
    <details class="text-tiny text-muted">
      <summary class="cursor-pointer select-none hover:text-ink">{{ t('team.message.viewTechnicalDetail') }}</summary>
      <p class="mt-1 whitespace-pre-wrap font-mono opacity-85">{{ entry.message }}</p>
    </details>
    <div class="flex flex-wrap gap-2">
      <button
        type="button"
        class="cursor-pointer rounded-md bg-ink px-3 py-1.5 text-small font-medium text-bg shadow-paper transition-[transform,opacity] duration-150 ease-out hover:opacity-90 active:translate-x-px active:translate-y-px active:shadow-none motion-reduce:transition-none"
        @click="invalidModelModalOpen = true"
      >
        {{ $t('invalidModel.fixAndOpenAgent', 'Corrigir para próximo modelo válido') }}
      </button>
      <button
        type="button"
        class="cursor-pointer rounded-md border border-line bg-paper px-3 py-1.5 text-small text-ink transition-colors duration-150 hover:bg-surface-2 motion-reduce:transition-none"
        @click="navigation.goTo('agentes')"
      >
        {{ $t('invalidModel.openAgentPage', 'Abrir página do agente') }}
      </button>
    </div>
    <InvalidModelModal
      :open="invalidModelModalOpen"
      :error-message="entry.message"
      :agent-id="invalidModelAgentId(entry.message)"
      @close="invalidModelModalOpen = false"
    />
  </div>
  <div
    v-else-if="entry.type === 'error'"
    class="flex flex-col gap-2 rounded-md border border-danger/30 bg-danger/5 px-3 py-2 text-caption text-danger"
    data-testid="log-error-entry"
  >
    <div class="flex items-start gap-2">
      <UiIcon class="mt-0.5 shrink-0" :path="ERROR_ICON_PATH" :size="ICON_SIZE" />
      <div class="min-w-0 flex-1 wrap-break-word">
        <p class="opacity-90">{{ entry.message }}</p>
      </div>
    </div>
  </div>
  <UsageLimitFailedNotice v-else-if="entry.type === 'usage-limit-failed'" :entry="entry" />
  <p v-else-if="entry.type === 'notice'" class="text-caption text-muted">{{ entry.text }}</p>
  <ul
    v-else-if="entry.type === 'task-result'"
    data-testid="task-result"
    class="flex min-w-0 flex-col gap-1 text-caption text-muted"
  >
    <ActivityRow :row="taskResultLine(entry)" />
  </ul>
  <ul
    v-else-if="entry.type === 'turn-continuation'"
    data-testid="turn-continuation"
    class="flex min-w-0 flex-col gap-1 text-caption text-muted"
  >
    <ActivityRow :row="continuationRow(entry, agentName(entry.agent))" />
  </ul>
  <ul
    v-else-if="entry.type === 'permission-result'"
    data-testid="permission-result"
    class="flex min-w-0 flex-col gap-1 text-caption text-muted"
  >
    <ActivityRow :row="permissionResultRow(entry)" />
  </ul>
  <ContextGraphModal
    v-if="entry.type === 'message' && graphModalOpen"
    :open="graphModalOpen"
    :project-id="graphModalProjectId"
    :title="t('team.message.graphTitle')"
    :query="graphModalQuery"
    :context-text="entry.text"
    :card-id="entry.itemId"
    :agent="entry.from !== 'user' ? entry.from : undefined"
    :meta-summary="graphModalMeta"
    @close="graphModalOpen = false"
  />
</template>
