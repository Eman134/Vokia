<script setup lang="ts">
defineProps<{ label: string; hint?: string }>()
</script>

<template>
  <div class="flex min-w-0 flex-1 basis-48 flex-col gap-0.5">
    <span class="text-control">{{ label }}</span>
    <span v-if="hint" class="text-small text-muted">{{ hint }}</span>
  </div>
</template>
