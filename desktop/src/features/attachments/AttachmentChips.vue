<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { Attachment } from './attachmentsApi'
import { formatSize } from './attachmentBlock'
import { attachmentIcon } from './attachmentIcons'
import { useAttachmentPreviews } from './useAttachmentPreviews'
import { isAudioFileName } from '../transcription/wavEncoder'
import { CHIP_TONE_CLASSES } from '../team/mentionChips'
import UiIcon from '../../ui/UiIcon.vue'
import UiImageViewer from '../../ui/UiImageViewer.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const { t } = useI18n()
const SAVING_LABEL = 'Anexando…'
const EXPAND_LABEL_PREFIX = 'Ampliar'
const EXPAND_BUTTON_CLASSES = `flex min-w-0 cursor-zoom-in items-center gap-1 rounded-full hover:text-accent ${INK_FOCUS_CLASSES}`

const props = defineProps<{
  attachments: Attachment[]
  saving: boolean
  transcribingId?: string | null
}>()
const emit = defineEmits<{
  remove: [id: string]
  transcribe: [attachment: Attachment]
}>()

const { previews, expanded } = useAttachmentPreviews(() => props.attachments)
</script>

<template>
  <ul v-if="attachments.length > 0 || saving" class="flex min-w-0 shrink items-center gap-1 overflow-x-auto">
    <li
      v-for="attachment in attachments"
      :key="attachment.id"
      :data-attachment="attachment.id"
      :class="['flex h-5 min-w-0 shrink-0 items-center gap-1 rounded-sm px-1.5 pr-0.5 text-tiny leading-none font-medium ring-1 ring-inset', CHIP_TONE_CLASSES.attachment]"
    >
      <button
        v-if="previews[attachment.path]"
        type="button"
        :class="EXPAND_BUTTON_CLASSES"
        :aria-label="`${EXPAND_LABEL_PREFIX} ${attachment.name}`"
        :title="`${attachment.name} (${formatSize(attachment.size)})`"
        data-testid="attachment-expand"
        @click.stop="expanded = attachment"
      >
        <img
          :src="previews[attachment.path]"
          :alt="attachment.name"
          class="size-3.5 shrink-0 rounded-sm object-cover"
        />
        <span class="max-w-28 truncate">{{ attachment.name }}</span>
      </button>
      <template v-else>
        <UiIcon :icon="attachmentIcon(attachment.name)" class="size-3 shrink-0 opacity-85" />
        <span class="max-w-28 truncate" :title="`${attachment.name} (${formatSize(attachment.size)})`">
          {{ attachment.name }}
        </span>
        <button
          v-if="isAudioFileName(attachment.name)"
          type="button"
          class="cursor-pointer rounded-full px-1.5 py-0.5 text-meta font-medium text-accent hover:bg-hover disabled:cursor-not-allowed disabled:opacity-50"
          :class="INK_FOCUS_CLASSES"
          :disabled="transcribingId === attachment.id"
          :title="t('transcription.panel.transcribeButton')"
          :data-testid="`transcribe-attachment-${attachment.id}`"
          @click.stop="emit('transcribe', attachment)"
        >
          {{
            transcribingId === attachment.id
              ? t('transcription.mic.transcribing')
              : t('transcription.attachments.transcribe')
          }}
        </button>
      </template>
      <button
        type="button"
        :aria-label="`Remover ${attachment.name}`"
        class="flex size-4 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted hover:bg-hover hover:text-ink"
        :class="INK_FOCUS_CLASSES"
        @click="emit('remove', attachment.id)"
      >
        ×
      </button>
    </li>
    <li v-if="saving" class="flex h-5 shrink-0 items-center rounded-sm bg-surface px-1.5 text-tiny text-muted">
      {{ SAVING_LABEL }}
    </li>
    <!-- Dentro da ul para manter raiz única: os pais passam class; o Teleport só deixa âncoras aqui. -->
    <UiImageViewer
      :src="expanded ? (previews[expanded.path] ?? null) : null"
      :alt="expanded?.name ?? ''"
      @close="expanded = null"
    />
  </ul>
</template>
