<script setup lang="ts">
import { computed } from 'vue'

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
    return { bg: 'bg-[#D97757]/18', text: 'text-[#C85D3B]', border: 'border-[#D97757]/40' }
  }
  if (normalized.value.includes('codex') || normalized.value.includes('openai')) {
    return { bg: 'bg-[#10A37F]/16', text: 'text-[#0E8A6B]', border: 'border-[#10A37F]/40' }
  }
  if (normalized.value.includes('gemini') || normalized.value.includes('antigravity') || normalized.value.includes('google')) {
    return { bg: 'bg-[#4285F4]/16', text: 'text-[#2B6DE0]', border: 'border-[#4285F4]/40' }
  }
  if (normalized.value.includes('opencode')) {
    return { bg: 'bg-accent-soft', text: 'text-accent', border: 'border-accent/35' }
  }
  return { bg: 'bg-surface-2', text: 'text-ink', border: 'border-line' }
})

const kind = computed<'claude' | 'codex' | 'gemini' | 'opencode' | 'other'>(() => {
  if (normalized.value.includes('claude') || normalized.value.includes('anthropic')) return 'claude'
  if (normalized.value.includes('codex') || normalized.value.includes('openai')) return 'codex'
  if (normalized.value.includes('gemini') || normalized.value.includes('antigravity') || normalized.value.includes('google')) return 'gemini'
  if (normalized.value.includes('opencode')) return 'opencode'
  return 'other'
})

const monogram = computed(() => {
  const source = (props.label?.trim() || props.providerId.trim() || '?').replace(/[^a-zA-Z0-9]/g, '')
  return (source.slice(0, 2) || '?').toUpperCase()
})
</script>

<template>
  <span
    class="inline-flex shrink-0 items-center justify-center rounded-full border select-none"
    :class="[palette.bg, palette.text, palette.border]"
    :style="{ width: `${size}px`, height: `${size}px` }"
    aria-hidden="true"
  >
    <svg
      v-if="kind === 'claude'"
      :width="Math.round(size * 0.58)"
      :height="Math.round(size * 0.58)"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2.1"
      stroke-linecap="round"
    >
      <path d="M12 3v18M4.2 7.5l15.6 9M19.8 7.5l-15.6 9" />
    </svg>
    <svg
      v-else-if="kind === 'codex'"
      :width="Math.round(size * 0.58)"
      :height="Math.round(size * 0.58)"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.9"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <polygon points="12 3 20 7.5 20 16.5 12 21 4 16.5 4 7.5" />
      <circle cx="12" cy="12" r="3" />
    </svg>
    <svg
      v-else-if="kind === 'gemini'"
      :width="Math.round(size * 0.58)"
      :height="Math.round(size * 0.58)"
      viewBox="0 0 24 24"
      fill="currentColor"
    >
      <path d="M12 2c.6 5.2 4.8 9.4 10 10-5.2.6-9.4 4.8-10 10-.6-5.2-4.8-9.4-10-10 5.2-.6 9.4-4.8 10-10Z" />
    </svg>
    <svg
      v-else-if="kind === 'opencode'"
      :width="Math.round(size * 0.58)"
      :height="Math.round(size * 0.58)"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <polyline points="8 9 4 12 8 15" />
      <polyline points="16 9 20 12 16 15" />
      <line x1="14" y1="6" x2="10" y2="18" />
    </svg>
    <span v-else class="font-mono text-[9px] font-bold leading-none">{{ monogram }}</span>
  </span>
</template>
