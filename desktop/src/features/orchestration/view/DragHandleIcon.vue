<script setup lang="ts">
const DOTS = [
  [2.5, 3],
  [7.5, 3],
  [2.5, 8],
  [7.5, 8],
  [2.5, 13],
  [7.5, 13],
] as const
</script>

<template>
  <svg class="shrink-0 text-faint group-hover:text-ink" width="10" height="16" viewBox="0 0 10 16" fill="currentColor" aria-hidden="true">
    <circle v-for="[cx, cy] in DOTS" :key="`${cx}-${cy}`" :cx="cx" :cy="cy" r="1.3" />
  </svg>
</template>
