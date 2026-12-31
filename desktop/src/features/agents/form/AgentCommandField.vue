<script setup lang="ts">
import { CONTROL_FOCUS_CLASSES } from '../../../ui/formControls'
import { COMMAND_LABEL, RESTORE_DEFAULT_LABEL } from '../agentesCopy'
import { LABEL_CLASSES } from './formClasses'
import type { AgentForm } from './useAgentForm'

const props = defineProps<{ form: AgentForm; inputId: string }>()
const emit = defineEmits<{ submit: [] }>()
const form = props.form
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <div class="flex items-baseline justify-between gap-3">
      <label :for="inputId" :class="LABEL_CLASSES">{{ COMMAND_LABEL }}</label>
      <button
        type="button"
        class="cursor-pointer text-caption text-muted hover:text-ink hover:underline disabled:cursor-not-allowed disabled:opacity-50"
        :disabled="form.submitting.value || form.choice.command.value === ''"
        @click="form.restoreDefaultCommand()"
      >
        {{ RESTORE_DEFAULT_LABEL }}
      </button>
    </div>
    <input
      :id="inputId"
      v-model="form.choice.command.value"
      :placeholder="form.choice.preset.value?.defaultCommand ?? ''"
      :disabled="form.submitting.value"
      :class="[
        'h-9 w-full min-w-0 rounded-md border bg-surface px-3 font-mono text-control text-ink placeholder:text-faint transition-[border-color,box-shadow]',
        CONTROL_FOCUS_CLASSES,
        form.commandError.value ? 'border-danger' : 'border-line',
      ]"
      :aria-invalid="Boolean(form.commandError.value) || undefined"
      @keydown.enter.prevent="emit('submit')"
    />
    <span v-if="form.commandError.value" role="alert" class="text-small text-danger">{{ form.commandError.value }}</span>
  </div>
</template>
