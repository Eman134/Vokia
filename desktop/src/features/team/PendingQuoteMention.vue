<script setup lang="ts">
import QuoteMention from './QuoteMention.vue'
import { useRequests } from './useRequests'

const requests = useRequests()
</script>

<template>
  <QuoteMention
    v-if="requests.pendingQuote"
    data-testid="composer-quote-chip"
    :author="requests.pendingQuote.author"
    :text="requests.pendingQuote.text"
    @remove="requests.clearPendingQuote()"
  />
</template>
