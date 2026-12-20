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
    class="inline-flex h-5 shrink-0 items-center gap-1 rounded-sm bg-surface-2 px-1.5 text-tiny font-medium text-danger"
  >
    <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <rect x="4" y="11" width="16" height="10" rx="2" />
      <path d="M8 11V7a4 4 0 0 1 8 0v4" />
    </svg>
    {{ t('agents.override.noFallbackLabel') }}
  </span>
</template>
