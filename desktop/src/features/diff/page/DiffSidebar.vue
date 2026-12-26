<script setup lang="ts">
import { GitCommitHorizontal, History } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import ChangesSidebar from './ChangesSidebar.vue'
import HistorySidebar from './HistorySidebar.vue'
import type { DiffPageState, DiffSidebarTab } from './useDiffPage'

const TAB_CLASSES = 'flex h-7 cursor-pointer items-center justify-center gap-1.5 rounded-sm px-2 text-caption font-medium transition-colors'
const ACTIVE_TAB_CLASSES = 'bg-surface text-ink shadow-seg'
const IDLE_TAB_CLASSES = 'text-muted hover:text-ink'

const props = defineProps<{
  page: DiffPageState
  flush?: boolean
  filterQuery?: string
  enableFileDrag?: boolean
}>()
const { t } = useI18n()
const { tab, changes } = props.page

const tabClass = (value: DiffSidebarTab) => [TAB_CLASSES, tab.value === value ? ACTIVE_TAB_CLASSES : IDLE_TAB_CLASSES]
</script>

<template>
  <aside
    :class="
      flush
        ? 'flex min-h-0 flex-1 flex-col overflow-hidden bg-surface'
        : 'flex max-h-[38vh] min-h-0 flex-col overflow-hidden rounded-md border border-line bg-surface @3xl/page:max-h-none'
    "
  >
    <div v-if="!flush" class="grid shrink-0 grid-cols-2 border-b border-line bg-surface-2/60 p-1">
      <button type="button" :class="tabClass('changes')" data-testid="diff-tab-changes" @click="tab = 'changes'">
        <UiIcon :icon="GitCommitHorizontal" :size="13" />
        <span>{{ t('diffPage.changesTab') }}</span>
        <span v-if="changes.entries.value.length > 0" class="rounded-full bg-surface-2 px-1.5 text-tiny tabular-nums">{{ changes.entries.value.length }}</span>
      </button>
      <button type="button" :class="tabClass('history')" data-testid="diff-tab-history" @click="tab = 'history'">
        <UiIcon :icon="History" :size="13" />
        <span>{{ t('diffPage.historyTab') }}</span>
      </button>
    </div>
    <ChangesSidebar
      v-if="tab === 'changes'"
      :page="page"
      :flush="flush"
      :filter-query="filterQuery"
      :enable-file-drag="enableFileDrag"
    />
    <HistorySidebar v-else :history="page.history" :git="page.git" />
  </aside>
</template>
