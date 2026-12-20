<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
</script>

<template>
  <span
    data-testid="no-fallback-badge"
    role="img"
    :title="t('agents.override.noFallbackTitle')"
    :aria-label="t('agents.override.noFallbackAria')"
    class="inline-flex size-5 shrink-0 items-center justify-center rounded-sm bg-surface-2 text-danger"
  >
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <rect x="4" y="11" width="16" height="10" rx="2" />
      <path d="M8 11V7a4 4 0 0 1 8 0v4" />
    </svg>
  </span>
</template>
