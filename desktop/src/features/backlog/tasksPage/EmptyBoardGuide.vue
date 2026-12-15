<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiEmpty from '../../../ui/UiEmpty.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import VokiaMascot from '../../brand/VokiaMascot.vue'
import { useBacklog } from '../useBacklog'
import { EMPTY_BOARD_SUGGESTIONS, FLOW_GUIDE_STEPS, type EmptyBoardSuggestion } from './emptyBoardSuggestions'
import { EMPTY_BOARD_CLASSES } from './tasksPageClasses'

const SUGGESTION_ICON_SIZE = 14

const { t } = useI18n()
const backlog = useBacklog()
const suggestionText = (id: EmptyBoardSuggestion['id'], field: string) => t(`backlog.emptySuggestions.${id}${field}`)

function startFrom(suggestion: EmptyBoardSuggestion): void {
  backlog.startRequest({
    title: suggestionText(suggestion.id, 'DraftTitle'),
    description: suggestionText(suggestion.id, 'DraftDesc'),
  })
}
</script>

<template>
  <div :class="EMPTY_BOARD_CLASSES">
    <UiEmpty class="pointer-events-auto max-h-full overflow-y-auto py-4" :title="t('backlog.emptyBoardTitle')" :text="t('backlog.emptyBoardText')">
      <template #mascot>
        <VokiaMascot look="tudo-em-dia" />
      </template>
      <template #action>
        <div
          data-testid="empty-board-flow-guide"
          class="mt-2 flex w-full max-w-[560px] flex-wrap items-center justify-center gap-2 rounded-md border border-line bg-surface/60 px-3 py-2 text-tiny"
        >
          <template v-for="(step, index) in FLOW_GUIDE_STEPS" :key="step">
            <span v-if="index > 0" class="text-faint" aria-hidden="true">→</span>
            <div class="flex items-center gap-1.5">
              <span class="font-semibold text-ink">{{ t(`backlog.flowGuide.${step}Step`) }}</span>
              <span class="text-muted">{{ t(`backlog.flowGuide.${step}Desc`) }}</span>
            </div>
          </template>
        </div>
        <div data-testid="empty-board-suggestions" class="mt-2 grid w-full max-w-[560px] grid-cols-1 gap-2 sm:grid-cols-2">
          <button
            v-for="suggestion in EMPTY_BOARD_SUGGESTIONS"
            :key="suggestion.id"
            type="button"
            :data-testid="`empty-board-suggestion-${suggestion.id}`"
            class="group flex cursor-pointer flex-col items-start gap-1 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover focus-visible:outline-2 focus-visible:outline-ink"
            @click="startFrom(suggestion)"
          >
            <span class="flex items-center gap-1.5 text-small font-semibold text-ink">
              <UiIcon :path="suggestion.icon" :size="SUGGESTION_ICON_SIZE" class="shrink-0 text-muted group-hover:text-ink" />
              <span>{{ suggestionText(suggestion.id, 'Title') }}</span>
            </span>
            <span class="line-clamp-2 text-tiny text-muted">{{ suggestionText(suggestion.id, 'Summary') }}</span>
          </button>
        </div>
      </template>
    </UiEmpty>
  </div>
</template>
