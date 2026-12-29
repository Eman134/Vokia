<script setup lang="ts">
import { computed } from 'vue'
import ProviderIcon from '../providers/ProviderIcon.vue'

const props = withDefaults(
  defineProps<{
    providerId: string
    label?: string
    size?: number
  }>(),
  {
    label: undefined,
    size: 24,
  },
)

const normalized = computed(() => props.providerId.trim().toLowerCase())

const palette = computed(() => {
  if (normalized.value.includes('claude') || normalized.value.includes('anthropic')) {
    return { bg: 'bg-provider-claude/14', border: 'border-provider-claude/35' }
  }
  if (normalized.value.includes('codex') || normalized.value.includes('openai')) {
    return { bg: 'bg-surface-2', border: 'border-line' }
  }
  if (normalized.value.includes('antigravity') || normalized.value === 'agy') {
    return { bg: 'bg-provider-antigravity/14', border: 'border-provider-antigravity/35' }
  }
  if (normalized.value.includes('gemini') || normalized.value.includes('google')) {
    return { bg: 'bg-provider-gemini/14', border: 'border-provider-gemini/35' }
  }
  if (normalized.value.includes('opencode')) {
    return { bg: 'bg-accent-soft', border: 'border-accent/35' }
  }
  return { bg: 'bg-surface-2', border: 'border-line' }
})
</script>

<template>
  <span
    class="inline-flex shrink-0 items-center justify-center rounded-full border text-ink select-none"
    :class="[palette.bg, palette.border]"
    :style="{ width: `${size}px`, height: `${size}px` }"
    aria-hidden="true"
  >
    <ProviderIcon :provider-id="providerId" :label="label" :size="Math.round(size * 0.62)" />
  </span>
</template>
