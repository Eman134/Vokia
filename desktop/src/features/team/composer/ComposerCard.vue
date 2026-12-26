<script setup lang="ts">
defineProps<{
  cardClass?: string | string[] | Record<string, boolean>
}>()
</script>

<template>
  <div class="@container/composer relative mx-auto flex w-[840px] max-w-[calc(100%-2rem)] min-w-0 flex-col gap-1.5">
    <slot name="menus" />
    <div
      data-composer-drop-zone
      :class="[
        'relative flex w-full min-w-0 flex-col gap-1.5 rounded-md border border-line bg-surface p-3 shadow-paper transition-colors focus-within:border-ink',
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
