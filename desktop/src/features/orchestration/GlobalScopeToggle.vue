<script setup lang="ts">
import { Globe } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

withDefaults(
  defineProps<{
    modelValue: boolean
    label?: string
    hint?: string
  }>(),
  {
    label: 'Global (todos os projetos)',
    hint: 'Quando ativo, fica disponível para seleção em qualquer projeto.',
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
}>()
</script>

<template>
  <label
    class="flex cursor-pointer items-start gap-2.5 rounded-md border px-3 py-2 transition-colors"
    :class="[
      modelValue
        ? 'border-accent/50 bg-accent-soft/35'
        : 'border-line bg-surface-2/40 hover:bg-surface-2',
      INK_FOCUS_CLASSES,
    ]"
  >
    <input
      :checked="modelValue"
      type="checkbox"
      class="mt-0.5 size-4 shrink-0 cursor-pointer accent-accent"
      @change="emit('update:modelValue', ($event.target as HTMLInputElement).checked)"
    />
    <span class="flex min-w-0 flex-1 flex-col gap-0.5">
      <span class="inline-flex items-center gap-1.5 text-caption font-medium text-ink">
        <Globe class="size-3.5 shrink-0 text-muted" />
        <span>{{ label }}</span>
      </span>
      <span class="text-tiny text-muted">{{ hint }}</span>
    </span>
  </label>
</template>
