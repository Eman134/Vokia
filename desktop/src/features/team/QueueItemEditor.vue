<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import { parseEditableQueueText, rebuildQueueText } from './queueItemText'

const props = defineProps<{
  text: string
  allowEmpty?: boolean
}>()

const emit = defineEmits<{
  save: [text: string]
  cancel: []
}>()

const { t } = useI18n()
const parsed = parseEditableQueueText(props.text)
const draft = ref(parsed.text)
const field = ref<HTMLTextAreaElement | null>(null)
const canSave = computed(() => draft.value.trim() !== '' || props.allowEmpty === true || parsed.hasAttachments)

onMounted(() => field.value?.focus())

function save(): void {
  if (!canSave.value) return
  emit('save', rebuildQueueText(parsed, draft.value))
}

function keep(): void {
  emit('cancel')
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
      v-model="draft"
      rows="2"
      :aria-label="t('team.queue.editorLabel')"
      class="w-full resize-none rounded-md border border-line bg-surface-2 px-3 py-2 text-label text-ink outline-none"
      :class="INK_FOCUS_CLASSES"
      @keydown="onKeydown"
    />
    <div class="flex justify-end gap-1">
      <UiButton variant="quiet" size="sm" @press="keep">{{ t('team.queue.keep') }}</UiButton>
      <UiButton variant="primary" size="sm" :disabled="!canSave" @press="save">{{ t('team.queue.save') }}</UiButton>
    </div>
  </div>
</template>
