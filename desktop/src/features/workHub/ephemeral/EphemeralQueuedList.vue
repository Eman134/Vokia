<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { extractAttachments } from '../../attachments/attachmentBlock'
import { toDisplayAttachments } from '../../attachments/displayAttachments'
import AttachmentPreviewList from '../../attachments/AttachmentPreviewList.vue'
import UserAvatar from '../../profile/UserAvatar.vue'
import { useUserProfile } from '../../profile/useUserProfile'
import { findAgentMentions } from '../../team/agentMentions'
import AgentPortrait from '../../team/AgentPortrait.vue'
import MarkdownText from '../../team/MarkdownText.vue'
import { splitPrototypeRequest } from '../../team/message/prototypeRequestBlock'
import PrototypeRequestChip from '../../team/message/PrototypeRequestChip.vue'
import { splitVoiceCall } from '../../team/message/voiceCallBlock'
import { PORTRAIT_SIZES } from '../../team/portraitArt'
import QueueMoveButtons from '../../team/QueueMoveButtons.vue'
import type { QueueMove } from '../../team/requestQueueRunner'
import { useRoster } from '../../team/useRoster'
import { USER_BUBBLE_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import type { PendingEphemeralTurn, QueuedEphemeralMessage } from './ephemeralTurnState'

const USER_AVATAR_SIZE = 28

const props = defineProps<{
  queuedMessages: QueuedEphemeralMessage[]
  speaking: PendingEphemeralTurn[]
  sendingId?: number | null
}>()

const emit = defineEmits<{
  sendNow: [id: number]
  remove: [id: number]
  startEdit: [id: number]
  cancelEdit: [id: number]
  move: [id: number, direction: QueueMove]
}>()

const { t } = useI18n()
const roster = useRoster()
const userProfile = useUserProfile()

function targetOf(item: QueuedEphemeralMessage): { id: string; name: string; knownAgent: boolean } {
  const mention = findAgentMentions(item.text, roster.agents)[0]
  if (mention) return { id: mention.agent.id, name: mention.agent.name, knownAgent: true }
  const fallbackId = props.speaking.length === 1 ? props.speaking[0]!.targetAgentId : item.target.targetAgentId
  const fallbackName = props.speaking.length === 1 ? props.speaking[0]!.targetAgentName : item.target.targetAgentName
  const knownAgent = roster.agents.some((agent) => agent.id === fallbackId)
  return { id: fallbackId, name: fallbackName, knownAgent }
}

const queuedParts = computed(
  () =>
    new Map(
      props.queuedMessages.map((item) => {
        const split = extractAttachments(item.text, { keepMarkers: true })
        const { text } = splitVoiceCall(split.text)
        const { text: displayText, prototype } = splitPrototypeRequest(text)
        const attachments = toDisplayAttachments(item.attachments, split.attachments)
        const target = targetOf(item)
        return [item.id, { text: displayText, prototype, attachments, target }]
      }),
    ),
)

function positionOf(item: QueuedEphemeralMessage): number {
  const targetId = queuedParts.value.get(item.id)!.target.id
  return (
    props.queuedMessages
      .filter((entry) => queuedParts.value.get(entry.id)!.target.id === targetId)
      .findIndex((entry) => entry.id === item.id) + 1
  )
}
</script>

<template>
  <ol
    v-if="queuedMessages.length > 0"
    :aria-label="t('team.queue.pendingLabel')"
    class="mt-3 flex w-full min-w-0 flex-col gap-3"
  >
    <li
      v-for="(item, index) in queuedMessages"
      :key="item.id"
      class="flex items-start justify-end gap-2.5"
      data-testid="ephemeral-queued-item"
    >
      <div class="flex max-w-3/4 flex-col items-end gap-1">
        <span class="flex flex-wrap items-center justify-end gap-2 text-caption text-muted">
          <span :class="['rounded-md px-1.5 font-semibold', item.editing ? 'bg-accent-soft text-ink' : 'bg-surface-2']">
            {{ item.editing ? t('team.queue.editingTag') : t('team.queue.pendingTag') }}
          </span>
          <span class="inline-flex items-center gap-1.5">
            <AgentPortrait
              v-if="queuedParts.get(item.id)!.target.knownAgent"
              :who="queuedParts.get(item.id)!.target.id"
              :size="PORTRAIT_SIZES.mention"
            />
            {{ t('team.queue.to', { name: queuedParts.get(item.id)!.target.name }) }}
          </span>
          <span class="tabular-nums" data-testid="queued-position">
            {{ t('team.queue.position', { position: positionOf(item), name: queuedParts.get(item.id)!.target.name }) }}
          </span>
        </span>
        <div
          v-if="queuedParts.get(item.id)!.prototype || queuedParts.get(item.id)!.text"
          :class="[
            'wrap-break-word whitespace-pre-wrap px-3 py-1.5 text-control text-muted opacity-70',
            USER_BUBBLE_CLASSES,
            item.editing && 'ring-1 ring-accent/60 opacity-100',
          ]"
        >
          <span v-if="queuedParts.get(item.id)!.prototype" class="flex flex-wrap items-start gap-1.5">
            <PrototypeRequestChip :prototype="queuedParts.get(item.id)!.prototype!" class="mt-0.5 shrink-0" />
            <MarkdownText
              v-if="queuedParts.get(item.id)!.text"
              :text="queuedParts.get(item.id)!.text"
              :attachments="queuedParts.get(item.id)!.attachments"
              agent-mentions
            />
          </span>
          <MarkdownText
            v-else
            :text="queuedParts.get(item.id)!.text"
            :attachments="queuedParts.get(item.id)!.attachments"
            agent-mentions
          />
        </div>
        <AttachmentPreviewList
          v-if="queuedParts.get(item.id)!.attachments.length > 0"
          :attachments="queuedParts.get(item.id)!.attachments"
          align="end"
        />
        <div class="flex flex-wrap justify-end gap-1">
          <UiButton
            v-if="!item.editing"
            variant="primary"
            size="sm"
            :disabled="sendingId === item.id"
            :title="t('team.queue.sendNowHint', { name: queuedParts.get(item.id)!.target.name })"
            data-testid="ephemeral-queued-send-now"
            @press="emit('sendNow', item.id)"
          >
            {{ t('team.queue.sendNow') }}
          </UiButton>
          <QueueMoveButtons
            v-if="!item.editing && queuedMessages.length > 1"
            :can-up="index > 0"
            :can-down="index < queuedMessages.length - 1"
            :target-name="queuedParts.get(item.id)!.target.name"
            @move="emit('move', item.id, $event)"
          />
          <UiButton
            v-if="item.editing"
            variant="quiet"
            size="sm"
            @press="emit('cancelEdit', item.id)"
          >
            {{ t('team.queue.cancelEdit') }}
          </UiButton>
          <UiButton
            v-else
            variant="quiet"
            size="sm"
            :aria-label="t('team.queue.editAria', { name: queuedParts.get(item.id)!.target.name })"
            data-testid="ephemeral-queued-edit"
            @press="emit('startEdit', item.id)"
          >
            {{ t('team.queue.edit') }}
          </UiButton>
          <UiButton
            variant="quiet"
            size="sm"
            :aria-label="t('team.queue.removeAria', { name: queuedParts.get(item.id)!.target.name })"
            data-testid="ephemeral-queued-cancel"
            @press="emit('remove', item.id)"
          >
            {{ t('team.queue.remove') }}
          </UiButton>
        </div>
      </div>
      <UserAvatar :size="USER_AVATAR_SIZE" :title="userProfile.displayName" />
    </li>
  </ol>
</template>
