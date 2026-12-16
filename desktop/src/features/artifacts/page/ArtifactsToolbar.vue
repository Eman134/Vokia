<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiSegmented from '../../../ui/UiSegmented.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import type { StateFilter } from '../artifactBrowse'
import { layoutOptions } from '../artifactsCopy'
import type { ArtifactsView } from '../artifactsView'

const SEARCH_CLASSES = `h-9 w-full min-w-0 rounded-md border border-line bg-surface pl-3 pr-8 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const SEARCH_CLEAR_CLASSES = `absolute right-1.5 top-1/2 -translate-y-1/2 cursor-pointer rounded-sm px-1.5 text-muted hover:text-ink ${INK_FOCUS_CLASSES}`

defineProps<{
  filterOptions: readonly { value: string; label: string }[]
  stateOptions: readonly { value: StateFilter; label: string }[]
}>()
const filter = defineModel<string>('filter', { required: true })
const state = defineModel<StateFilter>('state', { required: true })
const view = defineModel<ArtifactsView>('view', { required: true })

const { t } = useI18n()
const viewLayoutOptions = computed(() => layoutOptions())
</script>

<template>
  <div class="flex flex-wrap items-center gap-3">
    <UiSegmented v-model="filter" :options="filterOptions" :label="t('artifacts.filterLabel')" wrap />
    <div class="ml-auto flex min-w-0 flex-wrap items-center gap-2">
      <div class="relative w-64 max-w-full">
        <input
          v-model="view.query"
          type="text"
          :class="SEARCH_CLASSES"
          :aria-label="t('artifacts.searchLabel')"
          :placeholder="t('artifacts.searchPlaceholder')"
          data-testid="artifacts-search"
        />
        <button v-if="view.query" type="button" :class="SEARCH_CLEAR_CLASSES" :aria-label="t('artifacts.searchClear')" data-testid="artifacts-search-clear" @click="view.query = ''">×</button>
      </div>
      <UiSelect v-model="state" :options="stateOptions" :label="t('artifacts.stateFilterLabel')" data-testid="artifacts-state" />
      <UiSegmented v-model="view.layout" :options="viewLayoutOptions" :label="t('artifacts.layoutLabel')" data-testid="artifacts-layout" />
    </div>
  </div>
</template>
