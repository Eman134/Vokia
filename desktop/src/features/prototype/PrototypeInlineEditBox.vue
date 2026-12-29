<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPicker from '../agents/AgentPicker.vue'
import { discardAttachment } from '../attachments/attachmentsApi'
import AttachmentChips from '../attachments/AttachmentChips.vue'
import { useComposerAttachments, type AttachmentBatch } from '../attachments/useComposerAttachments'
import type { Agent } from '../team/events'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'

const MIN_WIDTH_REM = 24
const MAX_WIDTH_REM = 46
const BASE_PADDING_REM = 14
const CHAR_WIDTH_REM = 0.48
const EDGE_MARGIN_PX = 12
const MAX_TEXTAREA_HEIGHT_PX = 224

// "comment" fixa uma nota no elemento; "agent" pede a alteração a um agente.
const props = defineProps<{ x: number; y: number; layerId: string; mode: 'agent' | 'comment' }>()
const assignee = defineModel<Agent | null>('assignee', { default: null })

const emit = defineEmits<{
  submit: [prompt: string, attachments?: AttachmentBatch]
  close: []
}>()

const { t } = useI18n()
const promptText = ref('')
const inputRef = ref<HTMLTextAreaElement>()
const pickerOpen = ref(false)
const attachments = useComposerAttachments()

const hasContent = computed(
  () => promptText.value.trim().length > 0 || (props.mode === 'agent' && attachments.attachments.value.length > 0),
)
const canSend = computed(() => hasContent.value && (props.mode !== 'agent' || Boolean(assignee.value)) && !attachments.saving.value)

const boxWidthRem = computed(() => {
  const longestLine = promptText.value
    .split('\n')
    .reduce((max, line) => Math.max(max, line.length), 0)
  return Math.min(MAX_WIDTH_REM, Math.max(MIN_WIDTH_REM, BASE_PADDING_REM + longestLine * CHAR_WIDTH_REM))
})

const boxStyle = computed(() => ({
  left: `${Math.max(EDGE_MARGIN_PX, props.x)}px`,
  top: `${Math.max(EDGE_MARGIN_PX, props.y)}px`,
  width: `${boxWidthRem.value}rem`,
  maxWidth: `min(${MAX_WIDTH_REM}rem, calc(100% - ${EDGE_MARGIN_PX * 2}px))`,
}))

function resizeTextarea(): void {
  const el = inputRef.value
  if (!el) return
  el.style.height = 'auto'
  const cap = Math.min(MAX_TEXTAREA_HEIGHT_PX, Math.round(window.innerHeight * 0.4))
  const nextHeight = Math.min(el.scrollHeight, cap)
  el.style.height = `${nextHeight}px`
  el.style.overflowY = el.scrollHeight > cap ? 'auto' : 'hidden'
}

function clipboardFiles(event: ClipboardEvent): File[] {
  const direct = Array.from(event.clipboardData?.files ?? [])
  if (direct.length > 0) return direct
  return Array.from(event.clipboardData?.items ?? [])
    .filter((item) => item.kind === 'file')
    .map((item) => item.getAsFile())
    .filter((file): file is File => file !== null)
}

async function onPaste(event: ClipboardEvent): Promise<void> {
  if (props.mode !== 'agent') return
  const files = clipboardFiles(event)
  if (files.length === 0) return
  event.preventDefault()
  await attachments.addFiles(files)
}

function send(): void {
  if (!canSend.value) return
  const text = promptText.value.trim()
  const batch = props.mode === 'agent' && attachments.attachments.value.length > 0 ? attachments.take() : undefined
  emit('submit', text, batch)
  promptText.value = ''
  void nextTick(resizeTextarea)
}

function discardPendingAttachments(): void {
  if (attachments.attachments.value.length === 0) return
  const batch = attachments.take()
  if (batch.projectId === null) return
  for (const id of batch.ids) {
    void discardAttachment(batch.projectId, id).catch(() => {})
  }
}

function close(): void {
  discardPendingAttachments()
  emit('close')
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Enter' && !event.isComposing && !event.shiftKey) {
    event.preventDefault()
    send()
  } else if (event.key === 'Escape') {
    event.preventDefault()
    close()
  }
}

watch(promptText, () => {
  void nextTick(resizeTextarea)
})

onMounted(() => {
  inputRef.value?.focus()
  resizeTextarea()
})

onBeforeUnmount(() => {
  discardPendingAttachments()
})
</script>

<template>
  <div
    data-testid="prototype-inline-edit-box"
    :style="boxStyle"
    class="absolute z-25 flex min-w-0 flex-col gap-1.5 rounded-md border border-line bg-surface p-2 shadow-paper transition-[width] duration-100 ease-out motion-reduce:transition-none"
    @click.stop
    @pointerdown.stop
    @contextmenu.stop
  >
    <AttachmentChips
      v-if="mode === 'agent' && (attachments.attachments.value.length > 0 || attachments.saving.value)"
      :attachments="attachments.attachments.value"
      :saving="attachments.saving.value"
      class="px-1"
      @remove="attachments.remove($event)"
    />
    <textarea
      ref="inputRef"
      v-model="promptText"
      rows="1"
      data-testid="prototype-inline-input"
      :placeholder="t(mode === 'comment' ? 'prototype.commentPlaceholder' : 'prototype.editPlaceholder', { layer: layerId })"
      class="min-h-8 w-full min-w-0 resize-none bg-transparent px-2 py-1 text-caption leading-snug text-ink placeholder:text-faint focus:outline-none"
      @keydown="onKeydown"
      @paste="void onPaste($event)"
    />
    <div class="flex flex-wrap items-center justify-end gap-1.5">
      <AgentPicker
        v-if="mode === 'agent'"
        v-model="assignee"
        v-model:open="pickerOpen"
        trigger-variant="compact"
        popover-class="w-64"
        align="end"
        :label="t('prototype.assigneeLabel')"
        test-id="prototype-inline-assignee"
      />
      <UiButton
        variant="primary"
        size="sm"
        :disabled="!canSend"
        data-testid="prototype-inline-send"
        @press="send"
      >
        {{ t(mode === 'comment' ? 'prototype.addComment' : 'prototype.sendEdit') }}
      </UiButton>
      <UiCloseButton compact data-testid="prototype-inline-close" @press="close" />
    </div>
  </div>
</template>
