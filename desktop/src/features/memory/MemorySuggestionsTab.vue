<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import { useProjects } from '../projects/useProjects'
import MemoryCategoryBadge from './MemoryCategoryBadge.vue'
import MemoryCleanupGroup from './MemoryCleanupGroup.vue'
import { useLearningSuggestions } from './useLearningSuggestions'

const { t } = useI18n()
const store = useLearningSuggestions()
const projects = useProjects()
const projectId = computed(() => projects.selected?.id)

const OPERATION_KEYS = { add: 'opAdd', update: 'opUpdate', forget: 'opForget', create: 'opCreate' } as const

const hasSuggestions = computed(
  () => store.pendingMemorySuggestions.length > 0 || store.pendingCleanupSuggestions.length > 0,
)

function isBusy(id: string): boolean {
  return store.busyIds.has(id)
}
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col" data-testid="learning-suggestions-panel">
    <div class="flex shrink-0 items-center justify-between gap-2 border-b border-line px-3.5 py-3">
      <p class="text-caption text-muted">{{ t('memory.suggestions.hint') }}</p>
      <UiButton
        v-if="projectId !== undefined"
        variant="quiet"
        size="sm"
        :disabled="store.reviewing"
        @press="store.triggerReview(projectId)"
      >
        {{ store.reviewing ? t('memory.suggestions.analyzing') : t('memory.suggestions.reviewNow') }}
      </UiButton>
    </div>

    <p v-if="store.error" role="alert" class="px-3.5 pt-3 text-small text-danger">{{ store.error }}</p>

    <ul class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto px-3.5 py-3">
      <MemoryCleanupGroup v-if="store.pendingCleanupSuggestions.length > 0" :suggestions="store.pendingCleanupSuggestions" />
      <UiSkeleton v-if="store.loading && !hasSuggestions" type="list-item-two-line" :count="2" />
      <li v-else-if="!hasSuggestions" class="py-6 text-center text-caption text-muted">
        {{ t('memory.suggestions.empty') }}
      </li>
      <li
        v-for="item in store.pendingMemorySuggestions"
        :key="item.id"
        class="flex min-w-0 flex-col gap-2 rounded-md border border-line bg-surface p-3"
        :data-testid="`learning-suggestion-${item.id}`"
      >
        <div class="flex flex-wrap items-center gap-1.5">
          <MemoryCategoryBadge v-if="item.category" :category="item.category" />
          <span class="text-tiny text-muted">{{ t(`memory.suggestions.${OPERATION_KEYS[item.operation]}`) }}</span>
          <span class="text-tiny text-muted">
            · {{ item.sourceAgent ?? t('memory.list.teamAuthor') }}
            <template v-if="item.sourceCardId"> · {{ item.sourceCardId }}</template>
          </span>
        </div>
        <template v-if="item.previousContent">
          <p class="rounded-sm bg-surface-2 px-2 py-1.5 text-small text-muted line-through [overflow-wrap:anywhere]">
            {{ item.previousContent }}
          </p>
        </template>
        <p class="text-caption text-ink [overflow-wrap:anywhere]">{{ item.content }}</p>
        <p v-if="item.rationale" class="text-small text-muted [overflow-wrap:anywhere]">{{ item.rationale }}</p>
        <div class="flex items-center justify-end gap-2">
          <UiButton variant="quiet" size="sm" :disabled="isBusy(item.id)" @press="store.dismiss(item.id)">
            {{ t('memory.suggestions.discard') }}
          </UiButton>
          <UiButton variant="primary" size="sm" :disabled="isBusy(item.id)" @press="store.apply(item.id)">
            {{ isBusy(item.id) ? t('memory.suggestions.applying') : t('memory.suggestions.apply') }}
          </UiButton>
        </div>
      </li>
    </ul>
  </div>
</template>
