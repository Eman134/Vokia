<script setup lang="ts">
const SECTION_CLASSES = 'flex flex-col rounded-md border border-line bg-surface px-6 py-5.5'
const TITLE_CLASSES = 'text-card-title font-semibold text-ink'

defineProps<{
  title: string
  description: string
}>()
</script>

<template>
  <section :aria-label="title" :class="SECTION_CLASSES">
    <header class="flex flex-wrap items-baseline gap-2.5 pb-3">
      <h2 :class="TITLE_CLASSES">{{ title }}</h2>
      <span class="text-label text-muted">{{ description }}</span>
    </header>
    <slot />
  </section>
</template>
