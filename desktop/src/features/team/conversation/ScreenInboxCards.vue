<script setup lang="ts">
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
    <MemorySuggestionCard v-for="suggestion in inbox.memorySuggestions.value" :key="suggestion.id" :suggestion="suggestion" />
  </div>
</template>
