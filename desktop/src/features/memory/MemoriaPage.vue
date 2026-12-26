<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import { useProjects } from '../projects/useProjects'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useRoster } from '../team/useRoster'
import ContextGraphPanel from './ContextGraphPanel.vue'
import MemoryList from './MemoryList.vue'
import MemorySuggestionsTab from './MemorySuggestionsTab.vue'
import { useLearningSuggestions } from './useLearningSuggestions'

const { t } = useI18n()
const learningStore = useLearningSuggestions()
const roster = useRoster()
const projects = useProjects()

type MemoryTab = 'memories' | 'suggestions'
const activeTab = ref<MemoryTab>('memories')
const tabOptions = computed((): readonly { label: string; value: MemoryTab }[] => [
  { label: t('memory.tabs.memories', { count: learningStore.memories.length }), value: 'memories' },
  { label: t('memory.tabs.suggestions', { count: learningStore.pendingMemorySuggestions.length + learningStore.pendingCleanupSuggestions.length }), value: 'suggestions' },
])

const hasActiveFilters = computed(
  () => learningStore.agentFilter !== null || learningStore.searchQuery.trim() !== '',
)

onMounted(async () => {
  if (roster.agents.length === 0) void roster.load()
  void learningStore.bindEvents()
  await learningStore.load(projects.selected?.id)
  if (learningStore.pendingMemorySuggestions.length + learningStore.pendingCleanupSuggestions.length > 0) activeTab.value = 'suggestions'
})

const PAGE_CLASSES = `flex h-full min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-y-auto @3xl/page:overflow-hidden ${PAGE_INSET_CLASSES}`
const SECTIONS_CLASSES = 'flex min-h-0 flex-1 flex-col gap-4 @3xl/page:flex-row'
const SECTION_CLASSES = 'flex min-h-0 min-w-0 flex-col overflow-hidden rounded-md border border-line bg-surface'
const MEMORY_SECTION_CLASSES = `${SECTION_CLASSES} max-h-[560px] w-full shrink-0 @3xl/page:h-full @3xl/page:max-h-none @3xl/page:w-[380px] @5xl/page:w-[420px]`
const GRAPH_SECTION_CLASSES = `${SECTION_CLASSES} min-h-[420px] flex-1 @3xl/page:h-full`
</script>

<template>
  <section :class="PAGE_CLASSES">
    <div v-if="learningStore.pendingCount > 0" class="flex items-center gap-3">
      <UiPageHeader :title="t('memory.pageTitle')" />
      <span
        class="inline-flex items-center rounded-full bg-accent-soft px-2.5 py-0.5 text-tiny font-semibold text-accent"
      >
        {{ t('memory.pendingCount', { count: learningStore.pendingCount }) }}
      </span>
    </div>
    <UiPageHeader v-else :title="t('memory.pageTitle')" />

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

    <div :class="SECTIONS_CLASSES">
      <section :aria-label="t('memory.memoryAria')" :class="MEMORY_SECTION_CLASSES">
        <div class="shrink-0 border-b border-line px-3.5 py-3">
          <UiSegmented v-model="activeTab" :options="tabOptions" :label="t('memory.tabs.aria')" class="w-full" />
        </div>
        <MemoryList v-if="activeTab === 'memories'" />
        <MemorySuggestionsTab v-else />
      </section>
      <section :aria-label="t('memory.graphAria')" :class="GRAPH_SECTION_CLASSES">
        <ContextGraphPanel />
      </section>
    </div>
  </section>
</template>
