<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import { DONE_COLUMN_NAME } from '../backlogLabels'
import type { BacklogItem } from '../backlogTypes'
import { TEXT_INPUT_CLASSES } from './taskModalClasses'
import { useReturnTask } from './useReturnTask'
import { useTaskItem } from './useTaskItem'

const props = defineProps<{ item: BacklogItem }>()
const emit = defineEmits<{ openDiff: [] }>()

const { t } = useI18n()
const task = useTaskItem(() => props.item)
const returnTask = useReturnTask()
const requesting = ref(false)
const motive = ref('')
const newStageOnly = ref(true)
const submitting = ref(false)

async function submit(): Promise<void> {
  const text = motive.value.trim()
  if (text === '' || submitting.value) return
  submitting.value = true
  const instruction = newStageOnly.value ? t('backlog.modal.newStageInstruction', { motive: text }) : text
  motive.value = ''
  requesting.value = false
  try {
    await returnTask(props.item.id, instruction)
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div v-if="requesting" class="flex flex-wrap items-center justify-end gap-2">
    <input
      v-model="motive"
      :aria-label="t('backlog.modal.requestChangePlaceholder')"
      :placeholder="t('backlog.modal.requestChangePlaceholder')"
      :class="TEXT_INPUT_CLASSES"
      data-testid="review-change-input"
      @keydown.enter.prevent="submit"
    />
    <label class="inline-flex cursor-pointer items-center gap-1.5 text-caption text-ink">
      <input v-model="newStageOnly" type="checkbox" class="size-3.5 accent-accent" data-testid="review-triage-new-stage" />
      <span>{{ t('backlog.modal.triageNewStageOnly') }}</span>
    </label>
    <UiButton variant="quiet" size="sm" @press="requesting = false">{{ t('common.cancel') }}</UiButton>
    <UiButton
      variant="primary"
      size="lg"
      :disabled="motive.trim() === '' || submitting"
      data-testid="review-send-change"
      @press="submit"
    >
      {{ t('backlog.modal.sendChangeAndResume') }}
    </UiButton>
  </div>
  <template v-else>
    <UiButton
      variant="quiet"
      size="lg"
      :disabled="!item.worktreePath"
      :title="item.worktreePath ? t('delivery.diff.openButton') : t('delivery.diff.noWorktreeReason')"
      data-testid="open-card-diff"
      @press="emit('openDiff')"
    >
      {{ t('delivery.diff.openButton') }}
    </UiButton>
    <UiButton variant="quiet" size="lg" data-testid="return-to-ready" @press="requesting = true">
      {{ t('backlog.modal.requestChangeAction') }}
    </UiButton>
    <UiButton variant="approve" size="lg" data-testid="complete-item" @press="task.moveTo(DONE_COLUMN_NAME)">
      {{ t('backlog.modal.completeAction') }}
    </UiButton>
  </template>
</template>
