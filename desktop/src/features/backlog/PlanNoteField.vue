<script setup lang="ts">
import { useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

defineProps<{ agentName: string }>()
const model = defineModel<string>({ required: true })
const emit = defineEmits<{ submit: [] }>()

const { t } = useI18n()
const NOTE_ROWS = 3
const CONTROL_CLASSES = `w-full min-w-0 resize-y rounded-md border border-line bg-surface px-3 py-2 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`

const fieldId = useId()
const hintId = useId()
</script>

<template>
  <div class="flex flex-col gap-1">
    <label :for="fieldId" class="font-hand text-annotation text-muted">{{ t('backlog.plan.note.askAgent', { agent: agentName }) }}</label>
    <textarea
      :id="fieldId"
      v-model="model"
      :rows="NOTE_ROWS"
      :placeholder="t('backlog.plan.note.placeholder')"
      :aria-describedby="hintId"
      :class="CONTROL_CLASSES"
      data-testid="plan-note"
      @keydown.ctrl.enter.prevent="emit('submit')"
      @keydown.meta.enter.prevent="emit('submit')"
    />
    <small :id="hintId" class="text-meta text-muted">{{ t('backlog.plan.note.hint') }}</small>
  </div>
</template>
