<script setup lang="ts">
import { Brain, FolderTree } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { useLearningSuggestions } from '../../features/memory/useLearningSuggestions'
import { useProjects } from '../../features/projects/useProjects'
import { useWorkspaceTree } from '../../features/workspaceTree/useWorkspaceTree'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { useNavigation } from '../useNavigation'
import { BADGE_CLASSES, TOOL_ACTIVE_CLASSES, TOOL_BUTTON_CLASSES, TOOL_IDLE_CLASSES } from './topBarClasses'
import { useFilesPanelToggle } from './useFilesPanelToggle'

const MEMORY_PAGE = 'memoria'

const { t } = useI18n()
const projects = useProjects()
const navigation = useNavigation()
const learning = useLearningSuggestions()
const workspaceTree = useWorkspaceTree()
const filesPanel = useFilesPanelToggle()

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
  <UiTooltip v-if="filesPanel.available.value" :text="t('workspaceTree.toggleLabel')">
    <button
      type="button"
      data-testid="topbar-files-button"
      :aria-label="t('workspaceTree.toggleLabel')"
      :aria-pressed="filesPanel.shown.value"
      :class="[TOOL_BUTTON_CLASSES, filesPanel.shown.value ? TOOL_ACTIVE_CLASSES : TOOL_IDLE_CLASSES]"
      @click="filesPanel.toggle"
    >
      <UiIcon :icon="FolderTree" :size="14" />
      <span v-if="workspaceTree.changedCount > 0" data-testid="topbar-files-count" :class="[BADGE_CLASSES, 'bg-warn/20 text-warn-text']">{{ workspaceTree.changedCount }}</span>
    </button>
  </UiTooltip>
</template>
