<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import VokiaLogo from '../brand/VokiaLogo.vue'
import type { LearningSuggestion } from '../memory/learningApi'
import { useLearningSuggestions } from '../memory/useLearningSuggestions'
import AgentPortrait from './AgentPortrait.vue'
import { agentName } from './agents'
import { PORTRAIT_SIZES } from './portraitArt'
import { useRoster } from './useRoster'

const props = defineProps<{
  suggestion: LearningSuggestion
}>()

const { t, locale } = useI18n()
const learning = useLearningSuggestions()
const roster = useRoster()

const busy = computed(() => learning.busyIds.has(props.suggestion.id))
const senderName = computed(() =>
  props.suggestion.sourceAgent
    ? agentName(props.suggestion.sourceAgent)
    : t('team.memorySuggestions.systemAgent'),
)
const senderRole = computed(() =>
  props.suggestion.sourceAgent ? roster.profileOf(props.suggestion.sourceAgent)?.role : undefined,
)
const actionVerb = computed(() =>
  props.suggestion.kind === 'skill'
    ? t('team.memorySuggestions.suggestedSkill')
    : t('team.memorySuggestions.suggestedMemory'),
)
const timeLabel = computed(() =>
  new Intl.DateTimeFormat(locale.value, { hour: '2-digit', minute: '2-digit' }).format(
    props.suggestion.createdAt,
  ),
)
</script>

<template>
  <div
    class="group flex min-w-0 items-start gap-1.5"
    data-testid="conversation-memory-suggestion-card"
  >
    <span class="mt-0.5 flex shrink-0" aria-hidden="true">
      <AgentPortrait
        v-if="suggestion.sourceAgent"
        :who="suggestion.sourceAgent"
        :size="PORTRAIT_SIZES.stack"
      />
      <span
        v-else
        class="grid size-6 place-items-center rounded-full border border-line bg-surface-2 text-ink"
      >
        <VokiaLogo variant="cheio" :size="16" />
      </span>
    </span>

    <div class="flex min-w-0 flex-1 flex-col gap-1">
      <div class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
        <span class="text-control font-semibold text-ink">{{ senderName }}</span>
        <span v-if="senderRole" class="text-small text-muted">{{ senderRole }}</span>
        <span class="text-small text-muted">{{ actionVerb }}</span>
        <span
          v-if="suggestion.sourceCardId"
          class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny text-muted"
        >
          {{ suggestion.sourceCardId }}
        </span>
        <time class="text-small tabular-nums text-muted">{{ timeLabel }}</time>
      </div>

      <div class="max-w-xl rounded-md border border-line bg-surface px-3 py-2 shadow-paper">
        <div class="flex items-center gap-1.5">
          <span class="shrink-0 rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 text-tiny font-medium text-muted">
            {{ suggestion.kind === 'skill' ? t('team.memorySuggestions.kindSkill') : t('team.memorySuggestions.kindMemory') }}
          </span>
          <p class="min-w-0 flex-1 truncate text-caption font-semibold text-ink">
            {{ suggestion.title }}
          </p>
        </div>

        <p class="mt-1 whitespace-pre-wrap text-caption leading-snug text-ink/90">
          {{ suggestion.content }}
        </p>

        <p v-if="suggestion.rationale" class="mt-1 text-meta text-muted">
          {{ suggestion.rationale }}
        </p>

        <div class="mt-2 flex flex-wrap items-center gap-1.5">
          <UiButton
            variant="primary"
            size="sm"
            :disabled="busy"
            data-testid="memory-suggestion-accept"
            @press="learning.apply(suggestion.id)"
          >
            {{ t('team.memorySuggestions.accept') }}
          </UiButton>
          <UiButton
            variant="quiet"
            size="sm"
            :disabled="busy"
            data-testid="memory-suggestion-dismiss"
            @press="learning.dismiss(suggestion.id)"
          >
            {{ t('team.memorySuggestions.dismiss') }}
          </UiButton>
          <UiButton
            variant="quiet"
            size="sm"
            :disabled="busy"
            data-testid="memory-suggestion-ignore"
            @press="learning.snooze(suggestion.id)"
          >
            {{ t('team.memorySuggestions.ignoreForNow') }}
          </UiButton>
        </div>
      </div>
    </div>
  </div>
</template>
