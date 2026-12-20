<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../team/AgentPortrait.vue'
import UserAvatar from '../profile/UserAvatar.vue'
import UiMemoryCard from '../../ui/UiMemoryCard.vue'
import MemoryCategoryBadge from './MemoryCategoryBadge.vue'
import MemoryComposer from './MemoryComposer.vue'
import { MEMORY_CATEGORIES, type ProjectMemory } from './learningApi'
import { categoryLabelKey } from './memoryCategory'
import { useLearningSuggestions } from './useLearningSuggestions'

const MARKER_SIZE = 22
const CHIP_BASE_CLASSES = 'cursor-pointer rounded-full border px-2.5 py-1 text-tiny font-medium transition-colors'
const CHIP_ACTIVE_CLASSES = 'border-ink bg-ink text-bg'
const CHIP_IDLE_CLASSES = 'border-line bg-surface text-muted hover:text-ink'

const { t, locale } = useI18n()
const store = useLearningSuggestions()

const hasMemories = computed(() => store.memories.length > 0)

function authorLabel(mem: ProjectMemory): string {
  return mem.author ?? (mem.originType === 'manual' ? t('memory.list.yourPreference') : t('memory.list.teamAuthor'))
}

function usageTitle(mem: ProjectMemory): string {
  return mem.usage.lastSentAt === undefined
    ? t('memory.list.neverSent')
    : t('memory.list.lastSent', { date: new Date(mem.usage.lastSentAt).toLocaleString(locale.value) })
}

function originLabel(mem: ProjectMemory): string {
  return mem.originType === 'manual' ? t('memory.list.preferenceUsage') : `${mem.source} · ${mem.originType}`
}
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col">
    <div class="flex shrink-0 flex-col gap-3 border-b border-line px-3.5 py-3">
      <MemoryComposer />
      <div class="flex flex-wrap gap-1.5" role="group" :aria-label="t('memory.list.filterCategoryAria')">
        <button
          type="button"
          :class="[CHIP_BASE_CLASSES, store.categoryFilter === null ? CHIP_ACTIVE_CLASSES : CHIP_IDLE_CLASSES]"
          @click="store.categoryFilter = null"
        >
          {{ t('memory.list.filterAll') }}
        </button>
        <button
          v-for="category in MEMORY_CATEGORIES"
          :key="category"
          type="button"
          :class="[CHIP_BASE_CLASSES, store.categoryFilter === category ? CHIP_ACTIVE_CLASSES : CHIP_IDLE_CLASSES]"
          @click="store.categoryFilter = store.categoryFilter === category ? null : category"
        >
          {{ t(categoryLabelKey(category)) }}
        </button>
      </div>
    </div>

    <ol class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto px-3.5 py-3">
      <li v-for="mem in store.visibleMemories" :key="mem.id" class="flex min-w-0 items-start gap-2">
        <UserAvatar v-if="!mem.author" :size="MARKER_SIZE" />
        <AgentPortrait v-else :who="mem.author" :size="MARKER_SIZE" />
        <UiMemoryCard
          class="min-w-0 flex-1"
          :fact="mem.fact"
          :author="authorLabel(mem)"
          :usage="originLabel(mem)"
          @forget="store.forgetMemory(mem.id)"
        >
          <template #meta>
            <MemoryCategoryBadge :category="mem.category" />
            <span v-if="mem.pinned" class="text-tiny text-muted">{{ t('memory.list.chipPinned') }}</span>
            <span class="ml-auto text-tiny text-muted" :title="usageTitle(mem)">{{ t('memory.list.sentCount', { count: mem.usage.sentCount }, mem.usage.sentCount) }}</span>
          </template>
        </UiMemoryCard>
      </li>
      <li v-if="store.visibleMemories.length === 0" class="py-6 text-center text-caption text-muted">
        {{ hasMemories ? t('memory.list.noMatches') : t('memory.list.empty') }}
      </li>
    </ol>
  </div>
</template>
