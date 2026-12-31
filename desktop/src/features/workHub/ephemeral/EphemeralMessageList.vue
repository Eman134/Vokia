<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Copy, Mic } from 'lucide-vue-next'
import { extractAttachments } from '../../attachments/attachmentBlock'
import AttachmentPreviewList from '../../attachments/AttachmentPreviewList.vue'
import DecisionCard from '../../decisions/DecisionCard.vue'
import { useDecisions } from '../../decisions/useDecisions'
import ActivityRun from '../../team/ActivityRun.vue'
import type { VokiaMessage } from '../../team/events'
import MarkdownText from '../../team/MarkdownText.vue'
import AgentExchangeMessage from '../../team/message/AgentExchangeMessage.vue'
import { dayBreaks, toMs } from '../../team/message/dayBreaks'
import DayDivider from '../../team/message/DayDivider.vue'
import { splitPrototypeRequest, withoutPrototypeTargets } from '../../team/message/prototypeRequestBlock'
import PrototypeRequestChip from '../../team/message/PrototypeRequestChip.vue'
import { splitVoiceCall, withoutVoiceCall } from '../../team/message/voiceCallBlock'
import EconomyModeIcon from '../../team/message/EconomyModeIcon.vue'
import FallbackBadge from '../../team/message/FallbackBadge.vue'
import VoiceCallDivider from '../../team/message/VoiceCallDivider.vue'
import TurnUsageNotices from '../../team/message/TurnUsageNotices.vue'
import { formatCostUsd, formatUsageModel } from '../../team/messageUsageFormat'
import PermissionRow from '../../team/PermissionRow.vue'
import TokenUsageChart from '../../team/TokenUsageChart.vue'
import TurnPlanCard from '../../team/TurnPlanCard.vue'
import { useFeed } from '../../team/useFeed'
import { useRoster } from '../../team/useRoster'
import { useMinuteClock } from '../../../ui/useMinuteClock'
import type { EphemeralMessage, EphemeralRuntimeTurn } from './ephemeralApi'
import EphemeralAgentText from './EphemeralAgentText.vue'
import EphemeralErrorBanner from './EphemeralErrorBanner.vue'
import EphemeralInterruptedBlock from './EphemeralInterruptedBlock.vue'
import EphemeralPendingBlock from './EphemeralPendingBlock.vue'
import EphemeralQueuedList from './EphemeralQueuedList.vue'
import EphemeralSenderAvatar from './EphemeralSenderAvatar.vue'
import { roomProviderLabel } from './roomTurnTarget'
import { useEphemeral } from './useEphemeral'
import UserReplyNote from './UserReplyNote.vue'
import {
  parseEphemeralActivity,
  parseEphemeralUsage,
  speakingTurns,
  type DisplayEphemeralMessage,
  type PendingEphemeralTurn,
  type QueuedEphemeralMessage,
} from './ephemeralTurnState'

const props = defineProps<{
  roomId: string
  messages: DisplayEphemeralMessage[]
  pendingTurn?: PendingEphemeralTurn
  interruptedTurn?: EphemeralRuntimeTurn
  queuedMessages: QueuedEphemeralMessage[]
  providerId?: string | null
  providerLabel: string
  model?: string | null
  projectId: number | null
  turnError: string | null
  stopping: boolean
  sendingQueuedId?: number | null
  searchQuery?: string
}>()

const emit = defineEmits<{
  quote: [message: EphemeralMessage]
  graph: [message: EphemeralMessage]
  stop: []
  resumeInterrupted: []
  discardInterrupted: []
  removeQueued: [id: number]
  sendQueuedNow: [id: number]
  dismissError: []
}>()

const { t } = useI18n()
const roster = useRoster()
const feed = useFeed()
const decisions = useDecisions()
const ephemeral = useEphemeral()
const now = useMinuteClock()
const days = computed(() => dayBreaks(props.messages, (msg) => msg.id, (msg) => toMs(msg.createdAt)))
const speaking = computed(() => (props.pendingTurn ? speakingTurns(props.pendingTurn) : []))
const copiedMsgId = ref<number | null>(null)
let copiedTimer: ReturnType<typeof setTimeout> | undefined

onUnmounted(() => {
  clearTimeout(copiedTimer)
})

async function copyMessage(msg: EphemeralMessage): Promise<void> {
  if (!msg.text) return
  await navigator.clipboard.writeText(withoutPrototypeTargets(withoutVoiceCall(msg.text)))
  copiedMsgId.value = msg.id
  clearTimeout(copiedTimer)
  copiedTimer = setTimeout(() => {
    copiedMsgId.value = null
  }, 1500)
}

function formatMsgTime(ts: number): string {
  if (!ts) return ''
  try {
    return new Date(toMs(ts)).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  } catch {
    return ''
  }
}

function isKnownRosterAgent(agentId: string): boolean {
  const lower = agentId.toLowerCase()
  return roster.agents.some((a) => a.id.toLowerCase() === lower || a.name.toLowerCase() === lower)
}

function isDirectMessage(msg: DisplayEphemeralMessage): boolean {
  return !isKnownRosterAgent(msg.fromAgent)
}

function senderProviderId(msg: DisplayEphemeralMessage): string {
  return parsedUsages.value.get(msg.id)?.provider || msg.fromAgent || props.providerId || 'claude'
}

function senderDisplayName(msg: DisplayEphemeralMessage): string {
  if (isDirectMessage(msg)) return roomProviderLabel(senderProviderId(msg))
  return roster.nameOf(msg.fromAgent) || msg.fromAgent
}

function senderUsageModel(msg: DisplayEphemeralMessage): string {
  const usage = parsedUsages.value.get(msg.id)
  if (usage) {
    if (isDirectMessage(msg)) return usage.model?.trim() || ''
    return formatUsageModel(usage) ?? ''
  }
  if (msg.id === interruptedMessageId.value && props.interruptedTurn?.model) {
    if (isDirectMessage(msg)) return props.interruptedTurn.model
    const label = roomProviderLabel(props.interruptedTurn.providerId ?? null)
    return `${label} · ${props.interruptedTurn.model}`
  }
  return ''
}

function agentRoleOf(agentId: string): string {
  if (!isKnownRosterAgent(agentId)) return ''
  const found = roster.agents.find(
    (a) => a.id === agentId || a.name.toLowerCase() === agentId.toLowerCase(),
  )
  return found?.role ?? ''
}

function userPartsOf(text: string) {
  const split = extractAttachments(text, { keepMarkers: true })
  const { text: speech, voice } = splitVoiceCall(split.text)
  const { text: displayText, prototype } = splitPrototypeRequest(speech)
  return { text: displayText, voice, prototype, attachments: split.attachments }
}

function isAgentExchange(msg: DisplayEphemeralMessage): boolean {
  return msg.fromAgent !== 'user' && Boolean(msg.toAgent) && msg.toAgent !== 'user'
}

function toVokiaMessage(msg: DisplayEphemeralMessage): VokiaMessage {
  return {
    type: 'message',
    id: msg.id,
    from: msg.fromAgent,
    to: msg.toAgent,
    text: msg.text,
    time: toMs(msg.createdAt) || Date.now(),
    projectId: props.projectId,
    activity: parsedActivities.value.get(msg.id) ?? undefined,
    usage: parsedUsages.value.get(msg.id) ?? undefined,
  }
}

function matchesSearch(msg: DisplayEphemeralMessage): boolean {
  const q = props.searchQuery?.trim().toLowerCase()
  if (!q) return false
  return msg.text.toLowerCase().includes(q)
}

// Em mapa para o MarkdownText não reprocessar as mensagens a cada atualização do turno em andamento.
const userParts = computed(
  () => new Map(props.messages.filter((msg) => msg.fromAgent === 'user').map((msg) => [msg.id, userPartsOf(msg.text)])),
)

const parsedActivities = computed(() => {
  const map = new Map<number, ReturnType<typeof parseEphemeralActivity>>()
  for (const msg of props.messages) {
    if (msg.activity) map.set(msg.id, parseEphemeralActivity(msg.activity))
  }
  return map
})

const parsedUsages = computed(() => {
  const map = new Map<number, ReturnType<typeof parseEphemeralUsage>>()
  for (const msg of props.messages) {
    if (msg.usage) map.set(msg.id, parseEphemeralUsage(msg.usage))
  }
  return map
})

const interruptedMessageId = computed<number | null>(() => {
  if (props.pendingTurn || !props.interruptedTurn) return null
  const last = props.messages[props.messages.length - 1]
  if (!last || last.fromAgent === 'user' || isAgentExchange(last)) return null
  return last.id
})

const roomPermissions = computed(() => feed.permissions.filter((permission) => permission.roomId === props.roomId))

const roomDecisions = computed(() =>
  decisions.cards.filter((card) => card.kind !== 'permissao' && card.roomId === props.roomId),
)
</script>

<template>
  <div class="flex w-full min-w-0 flex-col gap-4">
    <template v-for="msg in messages" :key="msg.id">
      <DayDivider v-if="days.has(msg.id)" :day="days.get(msg.id)!" :now="now" />
      <VoiceCallDivider v-if="msg.fromAgent === 'user' && userParts.get(msg.id)!.voice?.first" :agent="msg.toAgent" />
      <!-- Mensagem do usuário -->
      <div
        v-if="msg.fromAgent === 'user'"
        :class="[
          'group ml-auto flex w-full min-w-0 max-w-[min(42rem,92%)] sm:max-w-[min(42rem,85%)] flex-col items-end gap-1 rounded-md transition-colors',
          matchesSearch(msg) && 'ring-2 ring-accent/50 bg-accent-soft/20 p-1',
        ]"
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
          <span v-if="userParts.get(msg.id)!.voice" role="img" :aria-label="t('voiceCall.message.spoken')" :title="t('voiceCall.message.spoken')" data-testid="voice-call-mark">
            <Mic class="size-3" aria-hidden="true" />
          </span>
        </div>
        <div
          v-if="userParts.get(msg.id)!.prototype || userParts.get(msg.id)!.text || userParts.get(msg.id)!.attachments.length === 0"
          :class="[
            'min-w-0 w-fit max-w-full overflow-hidden rounded-md bg-surface-2 px-3 py-2 sm:px-3.5 text-body text-ink [overflow-wrap:anywhere] transition-opacity',
            msg.pending ? 'opacity-85' : 'opacity-100',
          ]"
        >
          <div v-if="userParts.get(msg.id)!.prototype" class="flex min-w-0 max-w-full flex-wrap items-start gap-1.5">
            <PrototypeRequestChip :prototype="userParts.get(msg.id)!.prototype!" :project-id="projectId" class="mt-0.5 shrink-0" />
            <MarkdownText v-if="userParts.get(msg.id)!.text" :text="userParts.get(msg.id)!.text" :project-id="projectId" :attachments="userParts.get(msg.id)!.attachments" agent-mentions html-toggle />
          </div>
          <MarkdownText v-else :text="userParts.get(msg.id)!.text || msg.text" :project-id="projectId" :attachments="userParts.get(msg.id)!.attachments" agent-mentions html-toggle />
        </div>
        <AttachmentPreviewList
          v-if="userParts.get(msg.id)!.attachments.length > 0"
          :attachments="userParts.get(msg.id)!.attachments"
          align="end"
          savable
        />
      </div>

      <!-- Troca / delegação agente -> agente -->
      <AgentExchangeMessage
        v-else-if="isAgentExchange(msg)"
        :message="toVokiaMessage(msg)"
        @graph="emit('graph', msg)"
      />

      <!-- Mensagem do agente -->
      <div
        v-else
        :class="[
          'group flex min-w-0 items-start gap-2 rounded-md transition-colors',
          matchesSearch(msg) && 'ring-2 ring-accent/50 bg-accent-soft/20 p-1.5',
        ]"
      >
        <EphemeralSenderAvatar :agent-id="msg.fromAgent" :provider-id="isDirectMessage(msg) ? senderProviderId(msg) : null" />
        <div class="flex min-w-0 flex-1 flex-col gap-1">
          <div class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
            <span class="text-control font-semibold text-ink">{{ senderDisplayName(msg) }}</span>
            <span v-if="agentRoleOf(msg.fromAgent)" class="text-small text-muted">{{ agentRoleOf(msg.fromAgent) }}</span>
            <span v-if="msg.createdAt" class="text-tiny tabular-nums text-faint">{{ formatMsgTime(msg.createdAt) }}</span>
            <span v-if="senderUsageModel(msg)" class="inline-flex items-center gap-1 text-small text-muted">
              <span>· {{ senderUsageModel(msg) }}</span>
              <EconomyModeIcon :active="parsedUsages.get(msg.id)?.economyMode" />
            </span>
            <FallbackBadge :message="toVokiaMessage(msg)" />
            <span
              v-if="parsedUsages.get(msg.id)"
              class="inline-flex items-center gap-1.5 opacity-0 transition-opacity duration-150 group-hover:opacity-100 focus-within:opacity-100 motion-reduce:transition-none"
            >
              <span v-if="formatCostUsd(parsedUsages.get(msg.id)?.costUsd)" class="tabular-nums text-small text-muted">
                · {{ formatCostUsd(parsedUsages.get(msg.id)?.costUsd) }}
              </span>
              <TokenUsageChart :usage="parsedUsages.get(msg.id) ?? undefined" />
            </span>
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
          <TurnUsageNotices :usage="parsedUsages.get(msg.id)" :agent="senderDisplayName(msg)" />
          <UserReplyNote v-if="parsedActivities.get(msg.id)?.userReply" :text="parsedActivities.get(msg.id)!.userReply!" />
          <TurnPlanCard
            v-if="parsedActivities.get(msg.id)?.plan?.steps.length"
            :plan="parsedActivities.get(msg.id)!.plan!"
            status="completed"
            :project-id="projectId ?? undefined"
            :agent="msg.fromAgent"
            class="my-1"
          />
          <ActivityRun v-if="parsedActivities.get(msg.id)" :activity="parsedActivities.get(msg.id)!" />
          <EphemeralAgentText :text="msg.text" :project-id="projectId" :scope="{ agent: msg.fromAgent, roomId }" />
          <EphemeralInterruptedBlock
            v-if="interruptedTurn && msg.id === interruptedMessageId"
            inline
            :turn="interruptedTurn"
            :provider-label="providerLabel"
            :display-name="senderDisplayName(msg)"
            @resume="emit('resumeInterrupted')"
            @discard="emit('discardInterrupted')"
          />
        </div>
      </div>
    </template>

    <!-- Permissões e decisões pendentes inline na thread -->
    <div v-if="roomPermissions.length > 0 || roomDecisions.length > 0" class="flex w-full flex-col gap-2">
      <PermissionRow
        v-if="roomPermissions[0]"
        :key="roomPermissions[0].id"
        :permission="roomPermissions[0]"
        :pending-count="roomPermissions.length"
      />
      <DecisionCard
        v-for="card in roomDecisions"
        :key="card.key"
        :card="card"
        compact
      />
    </div>

    <!-- Estado do agente respondendo em tempo real -->
    <EphemeralPendingBlock
      v-for="turn in speaking"
      :key="`speaking-${turn.targetAgentId}-${turn.startedAt}`"
      :room-id="roomId"
      :pending-turn="turn"
      :provider-id="providerId"
      :model="model"
      :project-id="projectId"
      :stopping="stopping"
      @stop="emit('stop')"
    />

    <!-- Turno parado pelo usuário ou cortado ao fechar o app; quando não há mensagem acima, mostra avatar e metadados -->
    <EphemeralInterruptedBlock
      v-if="!pendingTurn && interruptedTurn && interruptedMessageId === null"
      :turn="interruptedTurn"
      :provider-label="providerLabel"
      @resume="emit('resumeInterrupted')"
      @discard="emit('discardInterrupted')"
    />

    <!-- Mensagens enfileiradas aguardando o fim do turno atual -->
    <EphemeralQueuedList
      :queued-messages="queuedMessages"
      :speaking="speaking"
      :sending-id="sendingQueuedId"
      @send-now="emit('sendQueuedNow', $event)"
      @remove="emit('removeQueued', $event)"
      @start-edit="ephemeral.startEditQueuedMessage(roomId, $event)"
      @cancel-edit="ephemeral.cancelEditQueuedMessage(roomId, $event)"
      @move="(id, direction) => ephemeral.moveQueuedMessage(roomId, id, direction)"
    />

    <EphemeralErrorBanner v-if="turnError" :message="turnError" @dismiss="emit('dismissError')" />
  </div>
</template>
