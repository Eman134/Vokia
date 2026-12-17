<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useRoster } from '../team/useRoster'
import ContextGraphPanel from './ContextGraphPanel.vue'
import MemoryList from './MemoryList.vue'
import LearningSuggestionsPanel from './LearningSuggestionsPanel.vue'
import { useLearningSuggestions } from './useLearningSuggestions'

const { t } = useI18n()
const learningStore = useLearningSuggestions()
const roster = useRoster()

const hasActiveFilters = computed(
  () => learningStore.agentFilter !== null || learningStore.searchQuery.trim() !== '',
)

onMounted(() => {
  if (roster.agents.length === 0) void roster.load()
})

const PAGE_CLASSES = `flex h-full min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-y-auto @3xl/page:overflow-hidden ${PAGE_INSET_CLASSES}`
const SECTIONS_CLASSES = 'flex min-h-0 flex-1 flex-col gap-4 @3xl/page:flex-row'
const SECTION_CLASSES = 'flex min-h-0 min-w-0 flex-col overflow-hidden rounded-md border border-line bg-surface'
const MEMORY_SECTION_CLASSES = `${SECTION_CLASSES} max-h-[420px] w-full shrink-0 @3xl/page:h-full @3xl/page:max-h-none @3xl/page:w-[300px] @5xl/page:w-[340px]`
const GRAPH_SECTION_CLASSES = `${SECTION_CLASSES} min-h-[420px] flex-1 @3xl/page:h-full`
</script>

<template>
  <main :class="PAGE_CLASSES">
    <div class="flex items-center gap-3">
      <UiPageHeader :title="t('memory.pageTitle')" />
      <span
        v-if="learningStore.pendingCount > 0"
        class="inline-flex items-center rounded-full bg-accent-soft px-2.5 py-0.5 text-tiny font-semibold text-accent"
      >
        {{ t('memory.pendingCount', { count: learningStore.pendingCount }) }}
      </span>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <input
        v-model="learningStore.searchQuery"
        type="search"
        :placeholder="t('memory.searchPlaceholder')"
        :aria-label="t('memory.searchAria')"
        class="h-8 w-full min-w-[min(220px,100%)] flex-1 rounded-md border border-line bg-surface px-2.5 text-caption text-ink placeholder:text-muted focus:border-ink focus:outline-none @lg/page:max-w-xs"
        data-testid="memory-search"
      />
      <div class="flex flex-wrap items-center gap-1.5" role="group" :aria-label="t('memory.filterByAgentAria')">
        <button
          type="button"
          class="cursor-pointer rounded-full border px-2.5 py-1 text-tiny font-medium transition-colors"
          :class="learningStore.agentFilter === null ? 'border-ink bg-ink text-bg' : 'border-line bg-surface text-muted hover:text-ink'"
          @click="learningStore.setAgentFilter(null)"
        >
          {{ t('memory.all') }}
        </button>
        <button
          v-for="agent in roster.agents"
          :key="agent.id"
          type="button"
          class="inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-1 text-tiny font-medium transition-colors"
          :class="learningStore.agentFilter === agent.id ? 'border-ink bg-ink text-bg' : 'border-line bg-surface text-ink hover:bg-hover'"
          @click="learningStore.setAgentFilter(learningStore.agentFilter === agent.id ? null : agent.id)"
        >
          <AgentPortrait :who="agent.id" :size="16" />
          <span>{{ agent.name }}</span>
        </button>
      </div>
      <button
        v-if="hasActiveFilters"
        type="button"
        class="h-8 cursor-pointer rounded-md border border-line bg-surface-2 px-2.5 text-caption text-muted hover:text-ink"
        @click="learningStore.clearFilters()"
      >
        {{ t('memory.clearFilters') }}
      </button>
    </div>

    <LearningSuggestionsPanel :title="t('memory.suggestionsTitle')" />
    <div :class="SECTIONS_CLASSES">
      <section :aria-label="t('memory.memoryAria')" :class="MEMORY_SECTION_CLASSES">
        <MemoryList />
      </section>
      <section :aria-label="t('memory.graphAria')" :class="GRAPH_SECTION_CLASSES">
        <ContextGraphPanel />
      </section>
    </div>
  </main>
</template>
