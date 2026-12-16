<script setup lang="ts">
import { computed, toRef } from 'vue'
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
import { USER_BUBBLE_CLASSES } from '../../../ui/handDrawn'
import MessageActions from './MessageActions.vue'
import { AVATAR_SIZE, ROW_LIST_CLASSES } from './messageStyle'
import ProtocolRowLine from './ProtocolRowLine.vue'
import { useMessageMeta } from './useMessageMeta'
import { useProtocolRow } from './useProtocolRow'

const props = defineProps<{ message: VokiaMessage }>()
const emit = defineEmits<{ graph: [] }>()

// Limita o comprimento da linha em monitores largos, já que o feed ocupa o painel inteiro.
const USER_TEXT_CLASSES =
  'w-fit max-w-[85%] md:max-w-xl lg:max-w-2xl wrap-break-word px-2.5 py-1 text-caption leading-snug'

const message = toRef(props, 'message')
const meta = useMessageMeta(message)
const protocolRow = useProtocolRow(message)
const content = computed(() => {
  const split = extractAttachments(props.message.text)
  const entities = extractEntityCards(split.text)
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
    text: entities.text,
    attachments: remainingAttachments,
    entityCards: entities.cards,
  }
})
const runCard = computed(() => {
  const title = runTitleOf(content.value.text)
  return title === undefined ? null : taskStartedRow(title)
})
</script>

<template>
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
      </div>
      <ul v-if="runCard" :class="[ROW_LIST_CLASSES, 'max-w-full']" data-testid="task-started">
        <ActivityRow :row="runCard" />
      </ul>
      <ProtocolRowLine v-else-if="protocolRow" :row="protocolRow" :item-id="message.itemId" />
      <div v-else-if="content.text !== '' || (content.attachments.length === 0 && content.entityCards.length === 0)" :class="[USER_TEXT_CLASSES, USER_BUBBLE_CLASSES]">
        <MarkdownText :text="content.text" agent-mentions />
      </div>
      <div
        v-if="content.entityCards.length > 0"
        class="mt-1 flex flex-wrap justify-end gap-2"
        data-testid="message-entity-cards"
      >
        <EntityMessageCard v-for="card in content.entityCards" :key="`${card.type}:${card.id}`" :card="card" />
      </div>
      <AttachmentPreviewList
        v-if="content.attachments.length > 0"
        :attachments="content.attachments"
        align="end"
        data-testid="message-attachments"
      />
    </div>
  </div>
</template>
