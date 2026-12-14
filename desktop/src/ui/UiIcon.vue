<script lang="ts">
import type { Component } from 'vue'

const DEFAULT_SIZE = 16
</script>

<script setup lang="ts">
withDefaults(defineProps<{ icon?: Component; path?: string; size?: number }>(), {
  icon: undefined,
  path: undefined,
  size: DEFAULT_SIZE,
})
</script>

<template>
  <component
    :is="icon"
    v-if="icon"
    :size="size"
    :stroke-width="1.75"
    aria-hidden="true"
  />
  <svg
    v-else-if="path"
    :width="size"
    :height="size"
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path :d="path" />
  </svg>
</template>
