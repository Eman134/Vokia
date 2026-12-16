<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useRequests } from '../useRequests'

const { t } = useI18n()
const requests = useRequests()
</script>

<template>
  <div
    v-if="requests.pendingQuote"
    class="flex items-center gap-2 rounded-sm border border-line bg-surface-2 px-2.5 py-1 text-tiny text-ink"
    data-testid="conversation-quote-preview"
  >
    <span class="shrink-0 font-semibold">{{ t('team.composer.quoting', { author: requests.pendingQuote.author }) }}</span>
    <span class="min-w-0 flex-1 truncate text-muted">{{ requests.pendingQuote.text }}</span>
    <button
      type="button"
      class="shrink-0 cursor-pointer rounded-sm px-1 text-muted hover:bg-hover hover:text-ink"
      :aria-label="t('team.composer.removeQuote')"
      @click="requests.clearPendingQuote()"
    >
      ×
    </button>
  </div>
</template>
