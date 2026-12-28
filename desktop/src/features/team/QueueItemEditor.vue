<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRequests, type QueuedRequest } from './useRequests'
import { splitPrototypeRequest } from './message/prototypeRequestBlock'
import { splitVoiceCall } from './message/voiceCallBlock'
import UiButton from '../../ui/UiButton.vue'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
const props = defineProps<{ request: QueuedRequest }>()
const { t } = useI18n()

const requests = useRequests()
const spoken = splitVoiceCall(props.request.text)
const prototypeReq = splitPrototypeRequest(spoken.text)
const text = ref(prototypeReq.text)
const field = ref<HTMLTextAreaElement | null>(null)

onMounted(() => field.value?.focus())

function save(): void {
  requests.saveEdit(props.request.id, `${prototypeReq.prefix}${text.value}${prototypeReq.block}${spoken.block}`)
}

function keep(): void {
  requests.cancelEdit(props.request.id)
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault()
    save()
  } else if (event.key === 'Escape') {
    // Sem isso o Esc também fecharia o popup que hospeda o editor.
    event.preventDefault()
    keep()
  }
}
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <textarea
      ref="field"
      v-model="text"
      rows="2"
      :aria-label="t('team.queue.editorLabel')"
      class="w-full resize-none rounded-md border border-line bg-surface-2 px-3 py-2 text-label text-ink outline-none" :class="INK_FOCUS_CLASSES"
      @keydown="onKeydown"
    />
    <div class="flex justify-end gap-1">
      <UiButton variant="quiet" size="sm" @press="keep">{{ t('team.queue.keep') }}</UiButton>
      <UiButton variant="primary" size="sm" :disabled="text.trim() === ''" @press="save">{{ t('team.queue.save') }}</UiButton>
    </div>
  </div>
</template>
