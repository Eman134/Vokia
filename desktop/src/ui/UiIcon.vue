<script lang="ts">
const DEFAULT_SIZE = 16
</script>

<script setup lang="ts">
withDefaults(defineProps<{ path: string; size?: number }>(), { size: DEFAULT_SIZE })
</script>

<template>
  <svg
    :width="size"
    :height="size"
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.45"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path :d="path" opacity="0.2" stroke-width="0.95" transform="translate(0.32 0.28)" />
    <path :d="path" />
  </svg>
</template>
