<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiInput from '../../ui/UiInput.vue'
import { HAND_MARK_CLASSES, INK_FOCUS_CLASSES, handReveal } from '../../ui/handDrawn'
import { useSettingsNav } from './useSettingsNav'

const ITEM_CLASSES = `group relative block w-full cursor-pointer rounded-md px-3 py-2 text-left text-control ${INK_FOCUS_CLASSES}`
const ITEM_ACTIVE_CLASSES = 'font-semibold text-ink'
const ITEM_IDLE_CLASSES = 'text-muted hover:bg-surface-2 hover:text-ink'
const ITEM_MARK_CLASSES = `${HAND_MARK_CLASSES} bottom-0.5 left-3 w-[calc(100%-1.5rem)]`
const NAV_CLASSES = 'flex w-full shrink-0 flex-col gap-3 @max-3xl/page:flex-row @max-3xl/page:flex-wrap @max-3xl/page:gap-x-6 @3xl/page:max-h-full @3xl/page:w-[210px] @3xl/page:overflow-y-auto'

const active = defineModel<string>({ required: true })

const { t } = useI18n()
const { query, groups, firstMatch } = useSettingsNav()

function openFirst(): void {
  if (firstMatch.value) active.value = firstMatch.value
}

// Com texto na busca, Escape limpa a busca; vazio, segue para o modal, que fecha.
function onEscape(event: KeyboardEvent): void {
  if (!query.value) return
  event.preventDefault()
  event.stopPropagation()
  query.value = ''
}
</script>

<template>
  <nav :aria-label="t('settings.sectionsAria')" :class="NAV_CLASSES">
    <div class="w-full p-0.5">
      <UiInput
        v-model="query"
        type="search"
        :placeholder="t('settings.search.placeholder')"
        :aria-label="t('settings.search.placeholder')"
        data-testid="settings-search"
        @keydown.enter.prevent="openFirst"
        @keydown.esc="onEscape"
      />
    </div>
    <div v-for="group in groups" :key="group.label" class="flex flex-col gap-0.5">
      <span class="px-3 pb-1 text-tiny font-semibold uppercase tracking-wide text-faint">{{ group.label }}</span>
      <button
        v-for="entry in group.entries"
        :key="entry.id"
        type="button"
        :aria-current="entry.id === active ? 'page' : undefined"
        :class="[ITEM_CLASSES, entry.id === active ? ITEM_ACTIVE_CLASSES : ITEM_IDLE_CLASSES]"
        @click="active = entry.id"
      >
        {{ entry.label }}
        <span v-for="match in entry.matches" :key="match" class="block truncate text-small font-normal text-muted">{{ match }}</span>
        <UiHandLine :class="[ITEM_MARK_CLASSES, handReveal(entry.id === active)]" />
      </button>
    </div>
    <p v-if="groups.length === 0" role="status" class="px-3 text-caption text-muted">{{ t('settings.search.empty') }}</p>
  </nav>
</template>
