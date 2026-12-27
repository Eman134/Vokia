<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPicker from '../agents/AgentPicker.vue'
import type { Agent } from '../team/events'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'

// "comment" fixa uma nota no elemento; "agent" pede a alteração a um agente.
const props = defineProps<{ x: number; y: number; layerId: string; mode: 'agent' | 'comment' }>()
const assignee = defineModel<Agent | null>('assignee', { default: null })

const emit = defineEmits<{
  submit: [prompt: string]
  close: []
}>()

const { t } = useI18n()
const promptText = ref('')
const inputRef = ref<HTMLInputElement>()
const pickerOpen = ref(false)

function send(): void {
  const text = promptText.value.trim()
  if (!text || (props.mode === 'agent' && !assignee.value)) return
  emit('submit', text)
  promptText.value = ''
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Enter') {
    event.preventDefault()
    send()
  } else if (event.key === 'Escape') {
    event.preventDefault()
    emit('close')
  }
}

onMounted(() => inputRef.value?.focus())
</script>

<template>
  <div
    data-testid="prototype-inline-edit-box"
    :style="{ left: `${props.x}px`, top: `${props.y}px` }"
    class="absolute z-25 flex w-96 max-w-[calc(100%-24px)] items-center gap-1.5 rounded-md border border-line bg-surface p-1.5 shadow-paper"
    @click.stop
    @pointerdown.stop
    @contextmenu.stop
  >
    <input
      ref="inputRef"
      v-model="promptText"
      type="text"
      data-testid="prototype-inline-input"
      :placeholder="t(mode === 'comment' ? 'prototype.commentPlaceholder' : 'prototype.editPlaceholder', { layer: layerId })"
      class="h-8 min-w-0 flex-1 bg-transparent px-2 text-caption text-ink placeholder:text-faint focus:outline-none"
      @keydown="onKeydown"
    />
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
    <UiButton variant="primary" size="sm" :disabled="!promptText.trim() || (mode === 'agent' && !assignee)" data-testid="prototype-inline-send" @press="send">
      {{ t(mode === 'comment' ? 'prototype.addComment' : 'prototype.sendEdit') }}
    </UiButton>
    <UiCloseButton compact data-testid="prototype-inline-close" @press="emit('close')" />
  </div>
</template>
