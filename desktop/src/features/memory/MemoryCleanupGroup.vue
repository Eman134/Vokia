<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import type { LearningSuggestion } from './learningApi'
import MemoryCategoryBadge from './MemoryCategoryBadge.vue'
import { useLearningSuggestions } from './useLearningSuggestions'

const props = defineProps<{ suggestions: readonly LearningSuggestion[] }>()

const { t } = useI18n()
const store = useLearningSuggestions()
const ids = computed(() => props.suggestions.map((item) => item.id))
const busy = computed(() => ids.value.some((id) => store.busyIds.has(id)))
</script>

<template>
  <section
    class="flex min-w-0 flex-col gap-2 rounded-md border border-warn/40 bg-warn-soft/40 p-3"
    data-testid="memory-cleanup-group"
  >
    <header class="flex flex-col gap-0.5">
      <h3 class="text-control font-semibold text-ink">
        {{ t('memory.cleanup.title', { count: suggestions.length }, suggestions.length) }}
      </h3>
      <p class="text-small text-muted">{{ t('memory.cleanup.hint') }}</p>
    </header>

    <ul class="flex flex-col gap-1.5">
      <li
        v-for="item in suggestions"
        :key="item.id"
        class="flex min-w-0 flex-col gap-1 rounded-sm border border-line bg-surface px-2.5 py-2"
      >
        <div class="flex items-center gap-1.5">
          <MemoryCategoryBadge v-if="item.category" :category="item.category" />
          <span class="min-w-0 flex-1 truncate text-caption text-ink" :title="item.content">{{ item.content }}</span>
        </div>
        <p class="text-small text-muted [overflow-wrap:anywhere]">{{ item.rationale }}</p>
        <div class="flex justify-end gap-1.5">
          <UiButton variant="quiet" size="sm" :disabled="busy" @press="store.dismiss(item.id)">
            {{ t('memory.cleanup.keep') }}
          </UiButton>
          <UiButton variant="quiet" size="sm" :disabled="busy" @press="store.apply(item.id)">
            {{ t('memory.cleanup.forget') }}
          </UiButton>
        </div>
      </li>
    </ul>

    <footer v-if="suggestions.length > 1" class="flex justify-end gap-2">
      <UiButton variant="quiet" size="sm" :disabled="busy" @press="store.dismissAll(ids)">
        {{ t('memory.cleanup.keepAll') }}
      </UiButton>
      <UiButton variant="primary" size="sm" :disabled="busy" @press="store.applyAll(ids)">
        {{ t('memory.cleanup.forgetAll', { count: suggestions.length }) }}
      </UiButton>
    </footer>
  </section>
</template>
