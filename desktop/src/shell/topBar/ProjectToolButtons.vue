<script setup lang="ts">
import { Brain, FolderTree, PanelRightClose, PanelRightOpen } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { useLearningSuggestions } from '../../features/memory/useLearningSuggestions'
import { useProjects } from '../../features/projects/useProjects'
import { useSidePanel } from '../../features/sidePanel/useSidePanel'
import { useWorkspaceTree } from '../../features/workspaceTree/useWorkspaceTree'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { useNavigation } from '../useNavigation'
import { BADGE_CLASSES, TOOL_ACTIVE_CLASSES, TOOL_BUTTON_CLASSES, TOOL_IDLE_CLASSES } from './topBarClasses'

const MEMORY_PAGE = 'memoria'

const { t } = useI18n()
const projects = useProjects()
const navigation = useNavigation()
const learning = useLearningSuggestions()
const panel = useSidePanel()
const tree = useWorkspaceTree()

// O botão de memória alterna: na página de memória ele volta à última página do projeto.
function toggleMemory(projectId: number): void {
  navigation.goTo(navigation.page === MEMORY_PAGE ? navigation.rememberedPage(projectId) : MEMORY_PAGE)
}
</script>

<template>
  <UiTooltip v-if="projects.selected" :text="t('app.topBar.memoryAndGraph')">
    <button
      type="button"
      data-testid="topbar-project-memory"
      :aria-label="t('app.topBar.memoryAndGraph')"
      :aria-pressed="navigation.page === MEMORY_PAGE"
      :class="[TOOL_BUTTON_CLASSES, navigation.page === MEMORY_PAGE ? TOOL_ACTIVE_CLASSES : TOOL_IDLE_CLASSES]"
      @click="toggleMemory(projects.selected.id)"
    >
      <UiIcon :icon="Brain" :size="15" />
      <span v-if="learning.pendingCount > 0" :class="[BADGE_CLASSES, 'bg-accent-soft text-accent']">{{ learning.pendingCount }}</span>
    </button>
  </UiTooltip>
  <UiTooltip v-if="tree.available" :text="t('sidePanel.toggleFiles')">
    <button
      type="button"
      data-testid="topbar-files-button"
      :aria-label="t('sidePanel.toggleFiles')"
      :aria-pressed="panel.isFilesActive"
      :class="[TOOL_BUTTON_CLASSES, panel.isFilesActive ? TOOL_ACTIVE_CLASSES : TOOL_IDLE_CLASSES]"
      @click="panel.toggleFiles()"
    >
      <UiIcon :icon="FolderTree" :size="14" />
      <span v-if="tree.changedCount > 0" data-testid="topbar-files-count" :class="[BADGE_CLASSES, 'bg-warn/20 text-warn-text']">{{ tree.changedCount }}</span>
    </button>
  </UiTooltip>
  <UiTooltip :text="t('sidePanel.toggle')">
    <button
      type="button"
      data-testid="topbar-panel-button"
      :aria-label="t('sidePanel.toggle')"
      :aria-pressed="panel.columnShown"
      :class="[TOOL_BUTTON_CLASSES, panel.columnShown ? TOOL_ACTIVE_CLASSES : TOOL_IDLE_CLASSES]"
      @click="panel.toggle()"
    >
      <UiIcon :icon="panel.columnShown ? PanelRightClose : PanelRightOpen" :size="14" />
    </button>
  </UiTooltip>
</template>
