<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { agentName, DEFAULT_RECIPIENT } from './agents'
import AgentPortrait from './AgentPortrait.vue'
import { PORTRAIT_SIZES } from './portraitArt'
import { useFeed } from './useFeed'
import { useRequests, type QueuedRequest } from './useRequests'
import QueueCardLink from './QueueCardLink.vue'
import QueueItemEditor from './QueueItemEditor.vue'
import UiButton from '../../ui/UiButton.vue'
import { USER_BUBBLE_CLASSES } from '../../ui/handDrawn'
import UserAvatar from '../profile/UserAvatar.vue'
import { useUserProfile } from '../profile/useUserProfile'
import { splitPrototypeRequest } from './message/prototypeRequestBlock'
import PrototypeRequestChip from './message/PrototypeRequestChip.vue'
import { withoutVoiceCall } from './message/voiceCallBlock'

const USER_AVATAR_SIZE = 28

const props = defineProps<{ request: QueuedRequest }>()

const { t } = useI18n()
const requests = useRequests()
const userProfile = useUserProfile()
// A instância resolvida (ex.: a réplica que executa o card) diz quem de fato vai receber.
const recipient = computed(() => props.request.target ?? props.request.to)
const feed = useFeed()
// Na thread do próprio card o vínculo é óbvio; nas demais telas o link diz de qual card é o pedido.
const showsCard = computed(() => props.request.itemId !== undefined && !(feed.screen.kind === 'thread' && feed.screen.itemId === props.request.itemId))
const position = computed(() => requests.projectQueue.filter((queued) => (queued.target ?? queued.to) === recipient.value).findIndex((queued) => queued.id === props.request.id) + 1)
const display = computed(() => splitPrototypeRequest(withoutVoiceCall(props.request.text)))
</script>

<template>
  <div class="flex items-start justify-end gap-2.5" data-testid="queued-entry">
    <div class="flex max-w-3/4 flex-col items-end gap-1">
      <span class="flex items-center gap-2 text-caption text-muted">
        <span class="rounded-md bg-surface-2 px-1.5 font-semibold">{{ t('team.queue.pendingTag') }}</span>
        <span v-if="recipient !== DEFAULT_RECIPIENT" class="inline-flex items-center gap-1.5">
          <AgentPortrait :who="recipient" :size="PORTRAIT_SIZES.mention" />
          {{ t('team.queue.to', { name: agentName(recipient) }) }}
        </span>
        <span v-if="position > 0" class="tabular-nums" data-testid="queued-position">{{ t('team.queue.position', { position, name: agentName(recipient) }) }}</span>
      </span>
      <QueueCardLink v-if="showsCard && request.itemId" :item-id="request.itemId" />
      <QueueItemEditor v-if="request.editing" :request="request" class="w-full" />
      <template v-else>
        <p
          :class="['wrap-break-word whitespace-pre-wrap px-3 py-1.5 text-control text-muted opacity-70', USER_BUBBLE_CLASSES]"
        >
          <span v-if="display.prototype" class="flex flex-wrap items-start gap-1.5">
            <PrototypeRequestChip :prototype="display.prototype" class="mt-0.5 shrink-0" />
            <span v-if="display.text">{{ display.text }}</span>
          </span>
          <template v-else>{{ display.text }}</template>
        </p>
        <div class="flex gap-1">
          <UiButton
            variant="primary"
            size="sm"
            :title="t('team.queue.sendNowHint', { name: agentName(recipient) })"
            data-testid="queued-send-now"
            @press="requests.sendNow(request.id)"
          >
            {{ t('team.queue.sendNow') }}
          </UiButton>
          <UiButton variant="quiet" size="sm" @press="requests.startEdit(request.id)">{{ t('team.queue.edit') }}</UiButton>
          <UiButton variant="quiet" size="sm" @press="requests.removeQueued(request.id)">{{ t('team.queue.remove') }}</UiButton>
        </div>
      </template>
    </div>
    <UserAvatar :size="USER_AVATAR_SIZE" :title="userProfile.displayName" />
  </div>
</template>
