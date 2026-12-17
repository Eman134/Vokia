<script setup lang="ts">
import AgentPortrait from '../AgentPortrait.vue'
import { MENTION_TRIGGER, type HighlightSegment } from '../composerMentions'
import InlineAttachmentChip from '../../attachments/InlineAttachmentChip.vue'
import DictationWordStream from '../../transcription/DictationWordStream.vue'
import type { LiveDictationWord } from '../../transcription/useVoiceRecorder'

defineProps<{
  segments: readonly HighlightSegment[]
  liveWords: LiveDictationWord[]
  spaceBeforeLive: boolean
  previewSrcOf: (attachmentId: string) => string | null
}>()
const emit = defineEmits<{ expand: [id: string]; remove: [id: string, name: string] }>()

// O ícone não pode ocupar largura no espelho, senão o texto desalinha do campo: só aparece sobre o @.
const AT_ICON_SIZE = 12
const FILE_MENTION_CLASSES = 'rounded-sm bg-accent-soft/50 text-accent underline decoration-accent/50 underline-offset-2'
</script>

<template>
  <template v-for="(segment, index) in segments" :key="index">
    <span v-if="segment.kind === 'text'" class="text-ink">{{ segment.text }}</span>
    <span v-else-if="segment.kind === 'task'" :data-task-mention="segment.itemId" class="font-mono text-accent">{{ segment.text }}</span>
    <span v-else-if="segment.kind === 'file'" :data-file-mention="segment.path" :class="FILE_MENTION_CLASSES">{{ segment.text }}</span>
    <span v-else-if="segment.kind === 'artifact'" :data-artifact-mention="segment.artifactId" :class="FILE_MENTION_CLASSES">{{ segment.text }}</span>
    <InlineAttachmentChip
      v-else-if="segment.kind === 'attachment'"
      :attachment-id="segment.attachmentId"
      :name="segment.name"
      :marker-text="segment.text"
      :preview-src="previewSrcOf(segment.attachmentId)"
      @expand="emit('expand', $event)"
      @remove="(id: string, name: string) => emit('remove', id, name)"
    />
    <span v-else :data-mention="segment.agent" class="relative text-accent"
      ><template v-if="segment.text.startsWith(MENTION_TRIGGER)"
        ><span class="absolute top-1/2 left-0 -translate-y-1/2"><AgentPortrait :who="segment.agent" :size="AT_ICON_SIZE" /></span
        ><span class="text-transparent">{{ MENTION_TRIGGER }}</span>{{ segment.text.slice(MENTION_TRIGGER.length) }}</template
      ><template v-else>{{ segment.text }}</template></span
    >
  </template>
  <template v-if="liveWords.length > 0">
    <span v-if="spaceBeforeLive">{{ ' ' }}</span>
    <DictationWordStream :words="liveWords" inline />
  </template>
</template>
