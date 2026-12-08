<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'

const { t } = useI18n()
const emit = defineEmits<{
  submit: [text: string]
}>()

const INPUT_CLASSES =
  'w-full rounded-md border border-line bg-surface px-3 py-2 text-control text-ink placeholder:text-faint'

const text = ref('')

function send(): void {
  const trimmed = text.value.trim()
  if (trimmed === '') return
  emit('submit', trimmed)
  text.value = ''
}
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <textarea
      v-model="text"
      :aria-label="t('backlog.planAdjust.label')"
      :placeholder="t('backlog.planAdjust.label')"
      rows="3"
      :class="INPUT_CLASSES"
    />
    <UiButton
      class="self-start"
      variant="primary"
      size="sm"
      :disabled="text.trim() === ''"
      @press="send"
    >
      {{ t('backlog.planAdjust.submit') }}
    </UiButton>
  </div>
</template>
