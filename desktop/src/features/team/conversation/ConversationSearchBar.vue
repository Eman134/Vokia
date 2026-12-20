<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, ChevronUp } from 'lucide-vue-next'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import { ICON_BUTTON_CLASSES, INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import { useFeed } from '../useFeed'
import type { ThreadSearch } from './useThreadSearch'

const BAR_CLASSES = 'flex shrink-0 items-center gap-2 border-b border-line bg-surface px-3 py-1.5'
const INPUT_CLASSES = `h-8 min-w-0 flex-1 rounded-md border border-line bg-bg px-2.5 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const OLDER_BUTTON_CLASSES = `cursor-pointer whitespace-nowrap rounded-md px-2 py-1 text-small font-medium text-muted hover:text-ink disabled:cursor-not-allowed disabled:opacity-60 ${INK_FOCUS_CLASSES}`

const props = defineProps<{ search: ThreadSearch }>()
const { t } = useI18n()
const feed = useFeed()
const input = ref<HTMLInputElement | null>(null)

// Ctrl+F com a barra já aberta devolve o foco e seleciona o termo, como no navegador.
function focusInput(): void {
  void nextTick(() => {
    input.value?.focus()
    input.value?.select()
  })
}

watch(() => props.search.open.value, (open) => open && focusInput(), { immediate: true })
defineExpose({ focusInput })

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') {
    event.preventDefault()
    props.search.close()
  } else if (event.key === 'Enter') {
    event.preventDefault()
    if (event.shiftKey) props.search.previous()
    else props.search.next()
  }
}
</script>

<template>
  <div :class="BAR_CLASSES" role="search" data-testid="conversation-search" @keydown="onKeydown">
    <input ref="input" v-model="search.query.value" type="search" :class="INPUT_CLASSES" :placeholder="t('team.search.placeholder')" :aria-label="t('team.search.label')" spellcheck="false" />
    <span class="min-w-14 text-center text-small tabular-nums text-muted" aria-live="polite" data-testid="conversation-search-count">
      <template v-if="search.query.value.trim() === ''" />
      <template v-else-if="search.matches.value.length === 0">{{ t('team.search.none') }}</template>
      <template v-else>{{ t('team.search.position', { current: search.position.value + 1, total: search.matches.value.length }) }}</template>
    </span>
    <button type="button" :class="ICON_BUTTON_CLASSES" :disabled="search.matches.value.length === 0" :aria-label="t('team.search.previous')" :title="t('team.search.previous')" @click="search.previous()">
      <UiIcon :icon="ChevronUp" :size="15" />
    </button>
    <button type="button" :class="ICON_BUTTON_CLASSES" :disabled="search.matches.value.length === 0" :aria-label="t('team.search.next')" :title="t('team.search.next')" @click="search.next()">
      <UiIcon :icon="ChevronDown" :size="15" />
    </button>
    <button v-if="feed.currentHistoryHasMore" type="button" :class="OLDER_BUTTON_CLASSES" :disabled="search.searchingOlder.value" @click="search.searchOlder()">
      {{ search.searchingOlder.value ? t('team.search.searchingOlder') : t('team.search.searchOlder') }}
    </button>
    <UiCloseButton @press="search.close()" />
  </div>
</template>
