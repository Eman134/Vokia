<script setup lang="ts">
import AgentPortrait from '../AgentPortrait.vue'
import { MENTION_TRIGGER, tokenLabel, type HighlightSegment } from '../composerMentions'
import { TOKEN_PREFIX_LENGTH, TOKEN_SUFFIX_LENGTH } from '../draftTokens'
import { CHIP_TONE_CLASSES, COMPOSER_CHIP_CLASSES } from '../mentionChips'
import InlineAttachmentChip from '../../attachments/InlineAttachmentChip.vue'
import DictationWordStream from '../../transcription/DictationWordStream.vue'
import type { LiveDictationWord } from '../../transcription/useVoiceRecorder'
import { fileIconSpec } from '../../workspaceTree/filePresentation'
import UiIcon from '../../../ui/UiIcon.vue'

defineProps<{
  segments: readonly HighlightSegment[]
  liveWords: LiveDictationWord[]
  spaceBeforeLive: boolean
  previewSrcOf: (attachmentId: string) => string | null
}>()
const emit = defineEmits<{ expand: [id: string]; remove: [id: string, name: string] }>()

// O ícone fica exatamente sobre o @ ou sobre o prefixo do token ([/ , [~ , [& ) para nunca
// truncar nomes curtos (ex.: "Scout", "Flint") nem criar espaços vazios nas pontas.
const AT_ICON_SIZE = 12
const TOKEN_ICON_SIZE = 11
const ARTIFACT_ICON = 'M4 2.5h5l3 3V13a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1zM9 2.5v3h3'
const GROUP_ICON = 'M2.5 4.5h3.8l1.4 1.5h5.8v6.5h-11z'

type TokenSegment = Extract<HighlightSegment, { kind: 'file' | 'artifact' | 'group' }>

function isToken(segment: TokenSegment): boolean {
  return segment.kind !== 'file' || segment.token
}

function iconOf(segment: TokenSegment): string {
  if (segment.kind === 'file') return fileIconSpec(segment.path).path
  return segment.kind === 'artifact' ? ARTIFACT_ICON : GROUP_ICON
}
</script>

<template>
  <template v-for="(segment, index) in segments" :key="index">
    <span v-if="segment.kind === 'text'" class="text-ink">{{ segment.text }}</span>

    <span
      v-else-if="segment.kind === 'task'"
      :data-task-mention="segment.itemId"
      :class="[COMPOSER_CHIP_CLASSES, CHIP_TONE_CLASSES.task]"
    >{{ segment.text }}</span>

    <span
      v-else-if="segment.kind === 'message'"
      :data-message-mention="segment.time"
      :class="[COMPOSER_CHIP_CLASSES, CHIP_TONE_CLASSES.message]"
    >{{ segment.text }}</span>

    <InlineAttachmentChip
      v-else-if="segment.kind === 'attachment'"
      :attachment-id="segment.attachmentId"
      :name="segment.name"
      :previewable="previewSrcOf(segment.attachmentId) !== null"
      @expand="emit('expand', $event)"
      @remove="(id: string, name: string) => emit('remove', id, name)"
    />

    <span
      v-else-if="segment.kind === 'agent'"
      :data-mention="segment.agent"
      :class="[COMPOSER_CHIP_CLASSES, CHIP_TONE_CLASSES.agent, 'relative']"
      ><template v-if="segment.text.startsWith(MENTION_TRIGGER)"
        ><span class="pointer-events-none absolute top-1/2 left-0.5 -translate-y-1/2"
          ><AgentPortrait :who="segment.agent" :size="AT_ICON_SIZE" /></span
        ><span class="text-transparent">{{ MENTION_TRIGGER }}</span>{{ segment.text.slice(MENTION_TRIGGER.length) }}</template
      ><template v-else>{{ segment.text }}</template></span
    >

    <span
      v-else
      :data-file-mention="segment.kind === 'file' ? segment.path : undefined"
      :data-artifact-mention="segment.kind === 'artifact' ? segment.artifactId : undefined"
      :data-group-mention="segment.kind === 'group' ? segment.groupId : undefined"
      :class="[COMPOSER_CHIP_CLASSES, CHIP_TONE_CLASSES[segment.kind]]"
      ><template v-if="isToken(segment)"
        ><span class="relative text-transparent"
          >{{ segment.text.slice(0, TOKEN_PREFIX_LENGTH)
          }}<UiIcon
            :path="iconOf(segment)"
            :size="TOKEN_ICON_SIZE"
            :class="['pointer-events-none absolute top-1/2 left-1 -translate-y-1/2 opacity-85', CHIP_TONE_CLASSES[segment.kind], 'bg-transparent! ring-0!']"
          /></span
        >{{ tokenLabel(segment.text) }}<span class="text-transparent">{{ segment.text.slice(-TOKEN_SUFFIX_LENGTH) }}</span></template
      ><template v-else>{{ segment.text }}</template></span
    >
  </template>
  <template v-if="liveWords.length > 0">
    <span v-if="spaceBeforeLive">{{ ' ' }}</span>
    <DictationWordStream :words="liveWords" inline />
  </template>
</template>
