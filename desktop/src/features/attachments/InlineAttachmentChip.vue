<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { CHIP_TONE_CLASSES, COMPOSER_CHIP_CLASSES } from '../team/mentionChips'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

const props = defineProps<{
  attachmentId: string
  name: string
  previewable: boolean
}>()

const emit = defineEmits<{
  expand: [id: string]
  remove: [id: string, name: string]
}>()

const { t } = useI18n()

function expand(): void {
  if (props.previewable) emit('expand', props.attachmentId)
}
</script>

<template>
  <!-- O texto tem a mesma largura do marcador `[nome]` do campo; o botão de remover flutua sem ocupar espaço. -->
  <span :data-attachment-inline="attachmentId" :class="[COMPOSER_CHIP_CLASSES, CHIP_TONE_CLASSES.attachment, 'group pointer-events-auto relative']"
    ><span class="text-transparent">[</span
    ><span
      :role="previewable ? 'button' : undefined"
      :tabindex="previewable ? 0 : undefined"
      :class="previewable ? ['cursor-zoom-in underline decoration-dotted underline-offset-2', INK_FOCUS_CLASSES] : ''"
      :title="previewable ? t('attachments.inline.expand', { name }) : name"
      @mousedown.prevent
      @click.stop="expand"
      @keydown.enter.prevent="expand"
      >{{ name }}</span
    ><span class="text-transparent">]</span
    ><button
      type="button"
      :aria-label="t('attachments.inline.remove', { name })"
      :class="[
        'absolute -top-1.5 -right-1.5 flex size-3.5 cursor-pointer items-center justify-center rounded-full border border-line bg-surface text-tiny leading-none text-muted opacity-0 group-hover:opacity-100 hover:text-ink focus-visible:opacity-100',
        INK_FOCUS_CLASSES,
      ]"
      @mousedown.prevent
      @click.stop="emit('remove', attachmentId, name)"
    >
      ×
    </button></span
  >
</template>
