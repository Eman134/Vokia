<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { ChevronDown, FolderTree } from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import DiffCount from './DiffCount.vue'
import DiffPing from './DiffPing.vue'
import DiffTotals from './DiffTotals.vue'
import PanelMark from './PanelMark.vue'
import ProjectPicker from './ProjectPicker.vue'
import { FILES_TARGET, useProjectPages } from './useProjectPages'

const BUTTON_CLASSES = `inline-flex h-8 min-w-0 shrink-0 cursor-pointer items-center gap-1.5 whitespace-nowrap rounded-full px-2.5 text-caption transition-colors motion-reduce:transition-none ${INK_FOCUS_CLASSES}`

// `compact`: só ícones, quando outras ações dividem a mesma pílula.
defineProps<{ compact: boolean }>()

const { t } = useI18n()
const pages = useProjectPages()
</script>

<template>
  <nav class="flex min-w-0 items-center gap-0.5" :aria-label="t('pages.aria')" data-testid="project-pages-bar">
    <ProjectPicker v-slot="{ label }" :trigger-class="`${BUTTON_CLASSES} text-ink hover:bg-hover`" panel-class="bottom-full left-0 mb-3">
      <span v-if="!compact" class="max-w-36 truncate max-md:hidden">{{ label }}</span>
      <UiIcon :icon="ChevronDown" :size="11" class="shrink-0 text-muted" />
    </ProjectPicker>
    <span class="mx-0.5 h-4 w-px shrink-0 bg-line" aria-hidden="true" />
    <UiTooltip v-for="item in pages.pages" :key="item.page" :text="item.label">
      <button
        type="button"
        :data-testid="`project-page-${item.page}`"
        :class="['relative', BUTTON_CLASSES, pages.isOpen(item.page) ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink']"
        :aria-pressed="pages.isOpen(item.page)"
        :aria-label="item.label"
        @click="pages.open(item.page)"
      >
        <UiIcon :icon="item.icon" :size="15" class="shrink-0" />
        <template v-if="!compact">
          <span class="truncate max-lg:hidden">{{ item.label }}</span>
          <DiffTotals v-if="item.page === 'diff'" class="max-md:hidden" />
          <DiffCount v-if="item.page === 'diff'" />
          <PanelMark v-if="item.page === 'diff'" class="max-lg:hidden" />
        </template>
        <DiffPing v-else-if="item.page === 'diff'" />
      </button>
    </UiTooltip>
    <UiTooltip v-if="pages.filesAvailable" :text="t('sidePanel.files')">
      <button
        type="button"
        data-testid="project-pages-files"
        :class="[BUTTON_CLASSES, pages.isFilesOpen ? 'bg-surface-2 text-ink' : 'text-muted hover:bg-hover hover:text-ink']"
        :aria-pressed="pages.isFilesOpen"
        :aria-label="t('sidePanel.files')"
        @click="pages.open(FILES_TARGET)"
      >
        <UiIcon :icon="FolderTree" :size="15" class="shrink-0" />
        <template v-if="!compact">
          <span class="truncate max-lg:hidden">{{ t('sidePanel.files') }}</span>
          <PanelMark class="max-lg:hidden" />
        </template>
      </button>
    </UiTooltip>
  </nav>
</template>
