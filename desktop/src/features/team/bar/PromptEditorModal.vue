<script setup lang="ts">
import { nextTick, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'

const { t } = useI18n()

const props = defineProps<{
  open: boolean
}>()

const emit = defineEmits<{
  close: []
  submit: []
}>()

const draft = defineModel<string>('draft', { required: true })
const textareaRef = ref<HTMLTextAreaElement | null>(null)

watch(
  () => props.open,
  async (isOpen) => {
    if (isOpen) {
      window.addEventListener('keydown', onWindowKeydown)
      await nextTick()
      textareaRef.value?.focus()
    } else {
      window.removeEventListener('keydown', onWindowKeydown)
    }
  },
  { immediate: true },
)

onUnmounted(() => {
  window.removeEventListener('keydown', onWindowKeydown)
})

function onWindowKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') {
    event.stopPropagation()
    emit('close')
  }
}

function onTextareaKeydown(event: KeyboardEvent): void {
  if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
    event.preventDefault()
    emit('submit')
  }
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-[1px]"
      data-testid="prompt-editor-modal"
      @mousedown.self="emit('close')"
    >
      <div
        role="dialog"
        aria-modal="true"
        :aria-label="t('team.promptEditor.dialogAria')"
        class="flex h-[82vh] w-[92vw] max-w-5xl flex-col gap-3 rounded-[24px] border border-line bg-surface p-5 shadow-paper"
      >
        <header class="flex items-center justify-between gap-2">
          <h2 class="text-control font-semibold text-ink">{{ t('team.promptEditor.title') }}</h2>
          <UiCloseButton @press="emit('close')" />
        </header>

        <textarea
          ref="textareaRef"
          v-model="draft"
          rows="10"
          :placeholder="t('team.promptEditor.placeholder')"
          class="min-h-0 flex-1 w-full resize-none rounded-[16px] bg-surface-2 p-4 text-body leading-relaxed text-ink placeholder:text-muted focus:ring-2 focus:ring-accent focus:outline-none"
          data-testid="prompt-editor-textarea"
          @keydown="onTextareaKeydown"
        />

        <footer class="flex items-center justify-between gap-2">
          <span class="text-small text-muted tabular-nums">{{ t('team.promptEditor.charCount', { count: draft.length }) }}</span>
          <div class="flex items-center gap-2">
            <UiButton variant="quiet" size="lg" @press="emit('close')">{{ t('common.done') }}</UiButton>
            <UiButton
              variant="primary"
              size="lg"
              :disabled="draft.trim() === ''"
              @press="emit('submit')"
            >
              {{ t('common.send') }} ↵
            </UiButton>
          </div>
        </footer>
      </div>
    </div>
  </Teleport>
</template>
