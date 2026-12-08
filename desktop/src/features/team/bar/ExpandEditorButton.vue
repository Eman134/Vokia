<script setup lang="ts">
import { useI18n } from 'vue-i18n'

defineEmits<{ press: [] }>()

const { t } = useI18n()
</script>

<template>
  <button
    type="button"
    class="ml-auto inline-flex size-6.5 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted transition-colors hover:bg-surface hover:text-ink"
    :title="t('team.composer.openExpandedEditor')"
    :aria-label="t('team.composer.openExpandedEditor')"
    aria-haspopup="dialog"
    @click="$emit('press')"
  >
    <svg viewBox="0 0 24 24" class="size-3.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="M15 3h6v6 M9 21H3v-6 M21 3l-7 7 M3 21l7-7" />
    </svg>
  </button>
</template>
