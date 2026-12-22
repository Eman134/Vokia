<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useRequests } from '../useRequests'

const { t } = useI18n()
const requests = useRequests()
</script>

<template>
  <div
    v-if="requests.pendingQuote"
    class="flex max-w-48 shrink-0 items-center gap-1 rounded-full border border-line bg-surface px-2 py-0.5 text-tiny text-ink"
    data-testid="composer-quote-chip"
  >
    <span class="truncate">{{ t('team.composer.quotingShort', { author: requests.pendingQuote.author }) }}</span>
    <button type="button" class="cursor-pointer text-muted hover:text-ink" :aria-label="t('team.composer.removeQuote')" @click="requests.clearPendingQuote()">×</button>
  </div>
</template>
