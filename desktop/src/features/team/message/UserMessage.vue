<script setup lang="ts">
import { computed, ref, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { Mic } from 'lucide-vue-next'
import { DEFAULT_RECIPIENT } from '../agents'
import ActivityRow from '../ActivityRow.vue'
import { taskStartedRow } from '../activitySummary'
import type { VokiaMessage } from '../events'
import MarkdownText from '../MarkdownText.vue'
import { extractEntityCards } from './entityCardBlock'
import EntityMessageCard from './EntityMessageCard.vue'
import { extractAttachments, normalizePathKey } from '../../attachments/attachmentBlock'
import AttachmentPreviewList from '../../attachments/AttachmentPreviewList.vue'
import { runTitleOf } from '../../backlog/runPrompt'
import UserAvatar from '../../profile/UserAvatar.vue'
import { INK_FOCUS_CLASSES, USER_BUBBLE_CLASSES } from '../../../ui/handDrawn'
import MessageActions from './MessageActions.vue'
import { AVATAR_SIZE, ROW_LIST_CLASSES } from './messageStyle'
import ProtocolRowLine from './ProtocolRowLine.vue'
import { splitPrototypeRequest } from './prototypeRequestBlock'
import PrototypeRequestChip from './PrototypeRequestChip.vue'
import { splitVoiceCall } from './voiceCallBlock'
import VoiceCallDetails from './VoiceCallDetails.vue'
import VoiceCallDivider from './VoiceCallDivider.vue'
import { useMessageMeta } from './useMessageMeta'
import { useProtocolRow } from './useProtocolRow'

const props = defineProps<{ message: VokiaMessage }>()
const emit = defineEmits<{ graph: [] }>()

// Limita o comprimento da linha em monitores largos, já que o feed ocupa o painel inteiro.
const USER_TEXT_CLASSES =
  'min-w-0 w-fit max-w-[min(42rem,92%)] sm:max-w-[min(42rem,85%)] overflow-hidden [overflow-wrap:anywhere] px-2.5 py-1 text-caption leading-snug'

const { t } = useI18n()
const detailsOpen = ref(false)
const message = toRef(props, 'message')
const meta = useMessageMeta(message)
const protocolRow = useProtocolRow(message)
const content = computed(() => {
  const split = extractAttachments(props.message.text, { keepMarkers: true })
  const spoken = splitVoiceCall(split.text)
  const entities = extractEntityCards(spoken.text)
  const prototypeReq = splitPrototypeRequest(entities.text)
  const cardPaths = new Set(
    entities.cards
      .map((card) => card.filePath)
      .filter((path): path is string => Boolean(path))
      .map((path) => normalizePathKey(path)),
  )
  const remainingAttachments = split.attachments.filter(
    (attachment) => !cardPaths.has(normalizePathKey(attachment.path)),
  )
  return {
    text: prototypeReq.text,
    fullText: split.text,
    voice: spoken.voice,
    prototype: prototypeReq.prototype,
    attachments: remainingAttachments,
    mentionedAttachments: split.attachments,
    entityCards: entities.cards,
  }
})
const runCard = computed(() => {
  const title = runTitleOf(content.value.text)
  return title === undefined ? null : taskStartedRow(title)
})
</script>

<template>
  <VoiceCallDivider v-if="content.voice?.first" :agent="message.to" />
  <div class="group flex min-w-0 flex-row-reverse items-start gap-1.5">
    <div class="mt-0.5 shrink-0">
      <UserAvatar :size="AVATAR_SIZE" :title="meta.speakerName('user')" />
    </div>
    <div class="flex min-w-0 flex-1 flex-col items-end gap-0.5">
      <div class="flex flex-wrap items-center justify-end gap-2">
        <MessageActions :message="message" @graph="emit('graph')" />
        <span class="text-control font-semibold text-ink">{{ meta.speakerName(message.from) }}</span>
        <span v-if="message.to !== DEFAULT_RECIPIENT" class="text-small text-muted">→ {{ meta.speakerName(message.to) }}</span>
        <time class="text-small tabular-nums text-muted">{{ meta.timeFormat.value.format(message.time) }}</time>
        <button
          v-if="content.voice && content.voice.notes.length > 0"
          type="button"
          :class="['-my-1 inline-flex size-7 cursor-pointer items-center justify-center rounded-sm border text-muted hover:text-ink', detailsOpen ? 'border-graphite' : 'border-transparent', INK_FOCUS_CLASSES]"
          :aria-expanded="detailsOpen"
          :aria-label="t('voiceCall.message.details')"
          :title="t('voiceCall.message.details')"
          data-testid="voice-call-details-toggle"
          @click="detailsOpen = !detailsOpen"
        >
          <Mic class="size-3.5" aria-hidden="true" />
        </button>
        <span v-else-if="content.voice" role="img" class="text-muted" :aria-label="t('voiceCall.message.spoken')" :title="t('voiceCall.message.spoken')" data-testid="voice-call-mark">
          <Mic class="size-3.5" aria-hidden="true" />
        </span>
      </div>
      <ul v-if="runCard" :class="[ROW_LIST_CLASSES, 'max-w-full']" data-testid="task-started">
        <ActivityRow :row="runCard" />
      </ul>
      <ProtocolRowLine v-else-if="protocolRow" :row="protocolRow" :item-id="message.itemId" />
      <div v-else-if="content.prototype || content.text !== '' || (content.attachments.length === 0 && content.entityCards.length === 0)" :class="[USER_TEXT_CLASSES, USER_BUBBLE_CLASSES]">
        <div v-if="content.prototype" class="flex min-w-0 max-w-full flex-wrap items-start gap-1.5">
          <PrototypeRequestChip :prototype="content.prototype" :project-id="message.projectId" class="mt-0.5 shrink-0" />
          <MarkdownText v-if="content.text !== ''" :text="content.text" :attachments="content.mentionedAttachments" agent-mentions html-toggle />
        </div>
        <MarkdownText v-else :text="content.text" :attachments="content.mentionedAttachments" agent-mentions html-toggle />
      </div>
      <VoiceCallDetails
        v-if="content.voice && detailsOpen"
        :agent-name="meta.speakerName(message.to)"
        :notes="content.voice.notes"
        :full-text="content.fullText"
      />
      <div
        v-if="content.entityCards.length > 0"
        class="mt-1 flex flex-wrap justify-end gap-1.5"
        data-testid="message-entity-cards"
      >
        <EntityMessageCard v-for="card in content.entityCards" :key="`${card.type}:${card.id}`" :card="card" />
      </div>
      <AttachmentPreviewList
        v-if="content.attachments.length > 0"
        :attachments="content.attachments"
        align="end"
        savable
        data-testid="message-attachments"
      />
    </div>
  </div>
</template>
