<script setup lang="ts">
defineProps<{ label: string }>()
</script>

<template>
  <span role="img" class="relative inline-flex size-2 shrink-0 items-center justify-center" :aria-label="label" :title="label">
    <span class="absolute inline-flex size-full rounded-full bg-accent/60 opacity-75 motion-safe:animate-ping" />
    <span class="relative inline-flex size-1.5 rounded-full bg-accent" />
  </span>
</template>
