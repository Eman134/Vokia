<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { SendHorizontal, X } from 'lucide-vue-next'
import { extractAttachments } from '../../attachments/attachmentBlock'
import AttachmentPreviewList from '../../attachments/AttachmentPreviewList.vue'
import { findAgentMentions } from '../../team/agentMentions'
import MarkdownText from '../../team/MarkdownText.vue'
import { splitPrototypeRequest } from '../../team/message/prototypeRequestBlock'
import PrototypeRequestChip from '../../team/message/PrototypeRequestChip.vue'
import { splitVoiceCall } from '../../team/message/voiceCallBlock'
import { useRoster } from '../../team/useRoster'
import type { PendingEphemeralTurn, QueuedEphemeralMessage } from './ephemeralTurnState'

const SEND_NOW_BUTTON_CLASSES =
  'inline-flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-md border border-line bg-surface text-muted transition-colors hover:border-graphite hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-50'

const props = defineProps<{
  queuedMessages: QueuedEphemeralMessage[]
  speaking: PendingEphemeralTurn[]
  sendingId?: number | null
}>()

const emit = defineEmits<{
  sendNow: [id: number]
  remove: [id: number]
}>()

const { t } = useI18n()
const roster = useRoster()

const queuedParts = computed(
  () =>
    new Map(
      props.queuedMessages.map((item) => {
        const split = extractAttachments(item.text, { keepMarkers: true })
        const { text } = splitVoiceCall(split.text)
        const { text: displayText, prototype } = splitPrototypeRequest(text)
        return [item.id, { text: displayText, prototype, attachments: split.attachments }]
      }),
    ),
)

function targetNameOf(item: QueuedEphemeralMessage): string {
  const mention = findAgentMentions(item.text, roster.agents)[0]
  if (mention) return mention.agent.name
  if (props.speaking.length === 1) return props.speaking[0].targetAgentName
  return item.target.targetAgentName
}
</script>

<template>
  <ol
    v-if="queuedMessages.length > 0"
    :aria-label="t('team.queue.pendingLabel')"
    class="flex w-full flex-col gap-2"
  >
    <li
      v-for="item in queuedMessages"
      :key="item.id"
      class="ml-auto flex w-full min-w-0 max-w-[min(42rem,92%)] sm:max-w-[min(42rem,85%)] flex-col items-end gap-1"
      data-testid="ephemeral-queued-item"
    >
      <div class="flex items-center gap-1.5 text-tiny text-muted">
        <span>{{ t('workHub.queuedLabel') }}</span>
        <button
          type="button"
          class="inline-flex size-4 cursor-pointer items-center justify-center rounded-sm text-muted hover:bg-hover hover:text-ink"
          :title="t('common.cancel')"
          :aria-label="t('common.cancel')"
          data-testid="ephemeral-queued-cancel"
          @click="emit('remove', item.id)"
        >
          <X class="size-3" />
        </button>
      </div>
      <div class="flex min-w-0 max-w-full items-center gap-1.5">
        <button
          type="button"
          :class="SEND_NOW_BUTTON_CLASSES"
          :disabled="sendingId === item.id"
          :title="t('workHub.sendQueuedNowHint', { name: targetNameOf(item) })"
          :aria-label="t('workHub.sendQueuedNowHint', { name: targetNameOf(item) })"
          data-testid="ephemeral-queued-send-now"
          @click="emit('sendNow', item.id)"
        >
          <SendHorizontal class="size-3.5" />
        </button>
        <div class="flex min-w-0 flex-col items-end gap-1">
          <div
            v-if="queuedParts.get(item.id)!.prototype || queuedParts.get(item.id)!.text"
            class="min-w-0 w-fit max-w-full overflow-hidden rounded-md border border-dashed border-line bg-surface px-3 py-2 sm:px-3.5 text-body text-muted [overflow-wrap:anywhere]"
          >
            <div v-if="queuedParts.get(item.id)!.prototype" class="flex min-w-0 max-w-full flex-wrap items-start gap-1.5">
              <PrototypeRequestChip :prototype="queuedParts.get(item.id)!.prototype!" class="mt-0.5 shrink-0" />
              <MarkdownText
                v-if="queuedParts.get(item.id)!.text"
                :text="queuedParts.get(item.id)!.text"
                :attachments="queuedParts.get(item.id)!.attachments"
                agent-mentions
              />
            </div>
            <MarkdownText
              v-else
              :text="queuedParts.get(item.id)!.text"
              :attachments="queuedParts.get(item.id)!.attachments"
              agent-mentions
            />
          </div>
          <AttachmentPreviewList :attachments="queuedParts.get(item.id)!.attachments" align="end" />
        </div>
      </div>
    </li>
  </ol>
</template>
