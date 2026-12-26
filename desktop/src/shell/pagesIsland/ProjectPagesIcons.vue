<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { FolderTree } from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'
import PingDot from './PingDot.vue'
import { ACTIVE_CLASSES, IDLE_CLASSES, SLIM_BUTTON_CLASSES } from './pagesClasses'
import { usePagePings } from './usePagePings'
import { FILES_TARGET, useProjectPages } from './useProjectPages'

const DISABLED_CLASSES = 'disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-muted'

const { t } = useI18n()
const pages = useProjectPages()
const pings = usePagePings()

// Sem projeto não há o que abrir: só o seletor, ao lado, fica ativo.
const hint = (label: string) => (pages.project ? label : `${label} · ${t('pages.chooseProject')}`)
</script>

<template>
  <button
    v-for="item in pages.pages"
    :key="item.page"
    type="button"
    :data-testid="`project-page-${item.page}`"
    :disabled="!pages.project"
    :class="['relative', SLIM_BUTTON_CLASSES, pages.isOpen(item.page) ? ACTIVE_CLASSES : IDLE_CLASSES, DISABLED_CLASSES]"
    :aria-pressed="pages.isOpen(item.page)"
    :aria-label="item.label"
    :title="hint(item.label)"
    @click="pages.open(item.page)"
  >
    <UiIcon :icon="item.icon" :size="16" />
    <PingDot v-if="pings.has(pages.project?.id, item.page)" />
  </button>
  <button
    v-if="pages.filesAvailable"
    type="button"
    data-testid="project-pages-files"
    :disabled="!pages.project"
    :class="[SLIM_BUTTON_CLASSES, pages.isFilesOpen ? ACTIVE_CLASSES : IDLE_CLASSES, DISABLED_CLASSES]"
    :aria-pressed="pages.isFilesOpen"
    :aria-label="t('sidePanel.files')"
    :title="hint(t('sidePanel.files'))"
    @click="pages.open(FILES_TARGET)"
  >
    <UiIcon :icon="FolderTree" :size="16" />
  </button>
</template>
