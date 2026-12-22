<script setup lang="ts">
import { computed, nextTick } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import { useProjects } from '../../projects/useProjects'
import { composerDraftKey, useConversationDrafts } from '../useConversationDrafts'
import { useFeed } from '../useFeed'

const SUGGESTION_ICONS = {
  'create-card': 'M3 4h10M3 8h7M3 12h5M12 10v4M10 12h4',
  'create-agent': 'M8 7.5a2.5 2.5 0 100-5 2.5 2.5 0 000 5zM3 14c0-2.5 2.2-4 5-4s5 1.5 5 4',
  'create-team': 'M5.5 7a2 2 0 100-4 2 2 0 000 4zM10.5 7a2 2 0 100-4 2 2 0 000 4zM2 13.5c0-2 1.5-3.2 3.5-3.2s3.5 1.2 3.5 3.2M9.5 10.5c1.7.3 3 1.4 3 3',
  'analyze-project': 'M7 12a5 5 0 100-10 5 5 0 000 10zM10.8 10.8L14 14',
} as const
const SUGGESTION_KEYS: Record<keyof typeof SUGGESTION_ICONS, string> = {
  'create-card': 'createCard',
  'create-agent': 'createAgent',
  'create-team': 'createTeam',
  'analyze-project': 'analyzeProject',
}
const FLOW_STEPS = ['card', 'thread', 'artifact'] as const

const props = defineProps<{
  interceptApply?: boolean
}>()

const emit = defineEmits<{
  pick: [prompt: string]
}>()

const { t } = useI18n()
const feed = useFeed()
const projects = useProjects()
const drafts = useConversationDrafts()

const suggestions = computed(() =>
  (Object.keys(SUGGESTION_ICONS) as (keyof typeof SUGGESTION_ICONS)[]).map((id) => ({
    id,
    icon: SUGGESTION_ICONS[id],
    title: t(`team.emptySuggestions.${SUGGESTION_KEYS[id]}Title`),
    prompt: t(`team.emptySuggestions.${SUGGESTION_KEYS[id]}Prompt`),
  })),
)

// A sugestão vira o rascunho do composer, com o cursor no fim para o usuário completar.
function apply(prompt: string): void {
  if (props.interceptApply) {
    emit('pick', prompt)
    return
  }
  drafts.setText(composerDraftKey('conversation', projects.selected?.id, feed.screen), prompt)
  void nextTick(() => {
    const input = document.querySelector<HTMLTextAreaElement>('textarea')
    input?.focus()
    input?.setSelectionRange(prompt.length, prompt.length)
  })
}
</script>

<template>
  <div
    data-testid="empty-feed-flow-guide"
    class="mt-2 flex w-full max-w-[540px] flex-wrap items-center justify-center gap-2 rounded-md border border-line bg-surface/60 px-3 py-2 text-tiny"
  >
    <template v-for="(step, index) in FLOW_STEPS" :key="step">
      <span v-if="index > 0" class="text-faint" aria-hidden="true">→</span>
      <div class="flex items-center gap-1.5">
        <span class="font-semibold text-ink">{{ t(`team.flowGuide.${step}Step`) }}</span>
        <span class="text-muted">{{ t(`team.flowGuide.${step}Desc`) }}</span>
      </div>
    </template>
  </div>
  <div data-testid="empty-feed-suggestions" class="mt-2 grid w-full max-w-[540px] grid-cols-1 gap-2 sm:grid-cols-2">
    <button
      v-for="item in suggestions"
      :key="item.id"
      type="button"
      :data-testid="`empty-suggestion-${item.id}`"
      class="group flex cursor-pointer flex-col items-start gap-1 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover focus-visible:outline-2 focus-visible:outline-ink"
      @click="apply(item.prompt)"
    >
      <span class="flex items-center gap-1.5 text-small font-semibold text-ink">
        <UiIcon :path="item.icon" :size="14" class="shrink-0 text-muted group-hover:text-ink" />
        <span>{{ item.title }}</span>
      </span>
      <span class="line-clamp-2 text-tiny text-muted">“{{ item.prompt.trim() }}…”</span>
    </button>
  </div>
</template>
