<script setup lang="ts">
defineProps<{
  cardClass?: string | string[] | Record<string, boolean>
  padding?: 'compact' | 'roomy'
}>()
</script>

<template>
  <div class="relative flex w-full min-w-0 flex-col gap-1.5">
    <slot name="menus" />
    <div
      data-composer-drop-zone
      :class="[
        'relative flex w-full min-w-0 flex-col gap-1.5 rounded-md border border-line bg-surface shadow-paper transition-colors focus-within:border-ink',
        padding === 'roomy' ? 'p-3' : 'p-2.5',
        cardClass,
      ]"
    >
      <slot name="chips" />
      <slot name="field" />
      <div class="flex items-center justify-between gap-2">
        <div class="flex min-w-0 items-center gap-1">
          <slot name="left" />
        </div>
        <div class="flex shrink-0 items-center gap-1.5">
          <slot name="right" />
        </div>
      </div>
    </div>
    <slot name="meta" />
  </div>
</template>
