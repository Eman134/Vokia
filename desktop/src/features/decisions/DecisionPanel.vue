<script setup lang="ts">
import { computed } from 'vue'
import UiButton from '../../ui/UiButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import { DECISIONS_COPY } from './decisionCopy'
import DecisionCard from './DecisionCard.vue'
import { useDecisions } from './useDecisions'

const decisions = useDecisions()
const panelResolved = computed(() => decisions.resolved.filter((entry) => entry.inPanel !== false))
</script>

<template>
  <div class="flex max-h-96 flex-col gap-3 overflow-y-auto">
    <UiEmpty v-if="decisions.cards.length === 0" class="py-4" :title="DECISIONS_COPY.emptyTitle" :text="DECISIONS_COPY.emptyText" />
    <ul v-else class="flex flex-col gap-2">
      <DecisionCard v-for="card in decisions.cards" :key="card.key" :card="card" />
    </ul>
    <section v-if="panelResolved.length > 0" :aria-label="DECISIONS_COPY.resolvedTitle">
      <p class="px-1 pb-1 text-caption text-muted">{{ DECISIONS_COPY.resolvedTitle }}</p>
      <ul class="flex flex-col gap-1">
        <li
          v-for="entry in panelResolved"
          :key="entry.key"
          class="flex items-center justify-between gap-2 rounded-md bg-surface-2 px-3 py-1.5"
        >
          <span class="wrap-break-word min-w-0 text-label text-ink">{{ entry.message }}</span>
          <UiButton
            v-if="entry.decisionId !== null && !entry.sent"
            variant="quiet"
            size="sm"
            @press="decisions.undo(entry.decisionId)"
          >
            {{ DECISIONS_COPY.undo }}
          </UiButton>
        </li>
      </ul>
    </section>
  </div>
</template>
