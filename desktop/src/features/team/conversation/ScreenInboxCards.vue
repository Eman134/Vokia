<script setup lang="ts">
import DecisionCard from '../../decisions/DecisionCard.vue'
import MemorySuggestionCard from '../MemorySuggestionCard.vue'
import PermissionRow from '../PermissionRow.vue'
import type { ScreenInbox } from './useScreenInbox'

defineProps<{ inbox: ScreenInbox }>()
</script>

<template>
  <div v-if="inbox.hasCards.value" class="mt-2 flex w-full min-w-0 flex-col gap-2">
    <PermissionRow
      v-if="inbox.permissions.value[0]"
      :key="inbox.permissions.value[0].id"
      :permission="inbox.permissions.value[0]"
      :pending-count="inbox.permissions.value.length"
    />
    <DecisionCard v-for="card in inbox.consents.value" :key="card.key" :card="card" as-message />
    <DecisionCard v-for="entry in inbox.resolvedDecisions.value" :key="`resolved-${entry.key}`" :card="entry.card!" :resolved="entry" as-message />
    <DecisionCard v-for="card in inbox.decisionCards.value" :key="card.key" :card="card" as-message />
    <MemorySuggestionCard v-for="suggestion in inbox.memorySuggestions.value" :key="suggestion.id" :suggestion="suggestion" />
  </div>
</template>
