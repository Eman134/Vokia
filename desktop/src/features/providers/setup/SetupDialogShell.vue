<script setup lang="ts">
import { nextTick, onMounted, ref, useId } from 'vue'
import { trapFocus } from '../../backlog/dialogFocus'

withDefaults(defineProps<{ title: string; sizeClasses: string; layerClass?: string; testid?: string }>(), {
  layerClass: 'z-60',
  testid: undefined,
})
const emit = defineEmits<{ close: [] }>()

const titleId = useId()
const dialog = ref<HTMLElement>()

onMounted(async () => {
  await nextTick()
  dialog.value?.focus()
})

</script>

<template>
  <div class="fixed inset-0 flex items-center justify-center bg-overlay p-4" :class="layerClass" @click.self="emit('close')">
    <section
      ref="dialog"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      :data-testid="testid"
      tabindex="-1"
      class="flex max-w-full flex-col gap-4 rounded-md border border-line bg-surface p-5 shadow-paper focus:outline-none"
      :class="sizeClasses"
      @keydown.esc.stop="emit('close')"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <header class="flex items-start justify-between gap-3">
        <div class="min-w-0">
          <h2 :id="titleId" class="text-control font-bold text-ink">{{ title }}</h2>
          <slot name="subtitle" />
        </div>
        <div class="flex shrink-0 items-center gap-2"><slot name="actions" /></div>
      </header>
      <slot />
    </section>
  </div>
</template>
