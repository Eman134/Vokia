<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { extractAttachments } from '../attachments/attachmentBlock'
import { toDisplayAttachments } from '../attachments/displayAttachments'
import AttachmentPreviewList from '../attachments/AttachmentPreviewList.vue'
import { agentName, DEFAULT_RECIPIENT } from './agents'
import AgentPortrait from './AgentPortrait.vue'
import MarkdownText from './MarkdownText.vue'
import { PORTRAIT_SIZES } from './portraitArt'
import { useFeed } from './useFeed'
import { useRequests, type QueueMoveScope, type QueuedRequest } from './useRequests'
import QueueCardLink from './QueueCardLink.vue'
import QueueMoveButtons from './QueueMoveButtons.vue'
import UiButton from '../../ui/UiButton.vue'
import { USER_BUBBLE_CLASSES } from '../../ui/handDrawn'
import UserAvatar from '../profile/UserAvatar.vue'
import { useUserProfile } from '../profile/useUserProfile'
import { splitPrototypeRequest } from './message/prototypeRequestBlock'
import PrototypeRequestChip from './message/PrototypeRequestChip.vue'
import { withoutVoiceCall } from './message/voiceCallBlock'

const USER_AVATAR_SIZE = 28

const props = defineProps<{
  request: QueuedRequest
  index?: number
  total?: number
}>()

const { t } = useI18n()
const requests = useRequests()
const userProfile = useUserProfile()
// A instância resolvida (ex.: a réplica que executa o card) diz quem de fato vai receber.
const recipient = computed(() => props.request.target ?? props.request.to)
const feed = useFeed()
// Na thread do próprio card o vínculo é óbvio; nas demais telas o link diz de qual card é o pedido.
const showsCard = computed(() => props.request.itemId !== undefined && !(feed.screen.kind === 'thread' && feed.screen.itemId === props.request.itemId))
const moveScope = computed<QueueMoveScope>(() => (feed.screen.kind === 'channel' || feed.screen.kind === 'thread' ? 'conversation' : 'project'))
const showMoveButtons = computed(() => !props.request.editing && (props.total ?? 0) > 1)
const position = computed(() => requests.projectQueue.filter((queued) => (queued.target ?? queued.to) === recipient.value).findIndex((queued) => queued.id === props.request.id) + 1)

const display = computed(() => {
  const split = extractAttachments(props.request.text, { keepMarkers: true })
  const proto = splitPrototypeRequest(withoutVoiceCall(split.text))
  const attachments = toDisplayAttachments(props.request.attachmentItems, split.attachments)
  return { text: proto.text, prototype: proto.prototype, attachments }
})
</script>

<template>
  <div class="flex items-start justify-end gap-2.5" data-testid="queued-entry">
    <div class="flex max-w-3/4 flex-col items-end gap-1">
      <span class="flex flex-wrap items-center justify-end gap-2 text-caption text-muted">
        <span :class="['rounded-md px-1.5 font-semibold', request.editing ? 'bg-accent-soft text-ink' : 'bg-surface-2']">
          {{ request.editing ? t('team.queue.editingTag') : t('team.queue.pendingTag') }}
        </span>
        <span v-if="recipient !== DEFAULT_RECIPIENT" class="inline-flex items-center gap-1.5">
          <AgentPortrait :who="recipient" :size="PORTRAIT_SIZES.mention" />
          {{ t('team.queue.to', { name: agentName(recipient) }) }}
        </span>
        <span v-if="position > 0" class="tabular-nums" data-testid="queued-position">{{ t('team.queue.position', { position, name: agentName(recipient) }) }}</span>
      </span>
      <QueueCardLink v-if="showsCard && request.itemId" :item-id="request.itemId" />
      <div
        v-if="display.prototype || display.text"
        :class="[
          'wrap-break-word whitespace-pre-wrap px-3 py-1.5 text-control text-muted opacity-70',
          USER_BUBBLE_CLASSES,
          request.editing && 'ring-1 ring-accent/60 opacity-100',
        ]"
      >
        <span v-if="display.prototype" class="flex flex-wrap items-start gap-1.5">
          <PrototypeRequestChip :prototype="display.prototype" class="mt-0.5 shrink-0" />
          <MarkdownText v-if="display.text" :text="display.text" :project-id="request.projectId" :attachments="display.attachments" agent-mentions />
        </span>
        <MarkdownText v-else :text="display.text" :project-id="request.projectId" :attachments="display.attachments" agent-mentions />
      </div>
      <AttachmentPreviewList v-if="display.attachments.length > 0" :attachments="display.attachments" align="end" />
      <div class="flex flex-wrap justify-end gap-1">
        <UiButton
          v-if="!request.editing"
          variant="primary"
          size="sm"
          :title="t('team.queue.sendNowHint', { name: agentName(recipient) })"
          data-testid="queued-send-now"
          @press="requests.sendNow(request.id)"
        >
          {{ t('team.queue.sendNow') }}
        </UiButton>
        <QueueMoveButtons
          v-if="showMoveButtons"
          :can-up="(index ?? 0) > 0"
          :can-down="(index ?? 0) < (total ?? 0) - 1"
          :target-name="agentName(recipient)"
          @move="requests.moveQueued(request.id, $event, moveScope)"
        />
        <UiButton
          v-if="request.editing"
          variant="quiet"
          size="sm"
          @press="requests.cancelEdit(request.id)"
        >
          {{ t('team.queue.cancelEdit') }}
        </UiButton>
        <UiButton
          v-else
          variant="quiet"
          size="sm"
          :aria-label="t('team.queue.editAria', { name: agentName(recipient) })"
          @press="requests.startEdit(request.id)"
        >
          {{ t('team.queue.edit') }}
        </UiButton>
        <UiButton
          variant="quiet"
          size="sm"
          :aria-label="t('team.queue.removeAria', { name: agentName(recipient) })"
          @press="requests.removeQueued(request.id)"
        >
          {{ t('team.queue.remove') }}
        </UiButton>
      </div>
    </div>
    <UserAvatar :size="USER_AVATAR_SIZE" :title="userProfile.displayName" />
  </div>
</template>
