<script setup lang="ts">
import { computed, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { FolderTree } from 'lucide-vue-next'
import UiIcon from '../../ui/UiIcon.vue'
import DiffPing from './DiffPing.vue'
import PingDot from './PingDot.vue'
import { ACTIVE_CLASSES, IDLE_CLASSES, SLIM_BUTTON_CLASSES } from './pagesClasses'
import { usePagePings } from './usePagePings'
import { FILES_TARGET, useProjectPages, type ProjectPageTarget } from './useProjectPages'

interface PageIcon {
  target: ProjectPageTarget
  testId: string
  label: string
  icon: Component
  open: boolean
  pinged: boolean
}

const DISABLED_CLASSES = 'disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-muted'

const { t } = useI18n()
const pages = useProjectPages()
const pings = usePagePings()

// Files entra logo antes do Diff, como na lista expandida.
const items = computed<PageIcon[]>(() => {
  const icons: PageIcon[] = pages.pages.map((item) => ({
    target: item.page,
    testId: `project-page-${item.page}`,
    label: item.label,
    icon: item.icon,
    open: pages.isOpen(item.page),
    pinged: pings.has(pages.project?.id, item.page),
  }))
  if (!pages.filesAvailable) return icons
  const files: PageIcon = { target: FILES_TARGET, testId: 'project-pages-files', label: t('sidePanel.files'), icon: FolderTree, open: pages.isFilesOpen, pinged: false }
  const diffIndex = icons.findIndex((item) => item.target === 'diff')
  return diffIndex < 0 ? [...icons, files] : [...icons.slice(0, diffIndex), files, ...icons.slice(diffIndex)]
})

// Sem projeto não há o que abrir: só o seletor, ao lado, fica ativo.
const hint = (label: string) => (pages.project ? label : `${label} · ${t('pages.chooseProject')}`)
</script>

<template>
  <button
    v-for="item in items"
    :key="item.target"
    type="button"
    :data-testid="item.testId"
    :disabled="!pages.project"
    :class="['relative', SLIM_BUTTON_CLASSES, item.open ? ACTIVE_CLASSES : IDLE_CLASSES, DISABLED_CLASSES]"
    :aria-pressed="item.open"
    :aria-label="item.label"
    :title="hint(item.label)"
    @click="pages.open(item.target)"
  >
    <UiIcon :icon="item.icon" :size="16" />
    <PingDot v-if="item.pinged" />
    <DiffPing v-else-if="item.target === 'diff'" />
  </button>
</template>
