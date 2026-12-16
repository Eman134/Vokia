<script setup lang="ts">
import { Brain, FolderTree } from 'lucide-vue-next'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useLearningSuggestions } from '../../features/memory/useLearningSuggestions'
import { useProjects } from '../../features/projects/useProjects'
import { useWorkspaceTree } from '../../features/workspaceTree/useWorkspaceTree'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { useNavigation } from '../useNavigation'
import { useShellLayout } from '../useShellLayout'
import { BADGE_CLASSES, TOOL_ACTIVE_CLASSES, TOOL_BUTTON_CLASSES, TOOL_IDLE_CLASSES } from './topBarClasses'

const MEMORY_PAGE = 'memoria'

const { t } = useI18n()
const projects = useProjects()
const navigation = useNavigation()
const shellLayout = useShellLayout()
const workspaceTree = useWorkspaceTree()
const learning = useLearningSuggestions()
const filesShown = computed(() => shellLayout.showFilesEdgeTab && workspaceTree.visible)

// O botão de memória alterna: na página de memória ele volta à última página do projeto.
function toggleMemory(projectId: number): void {
  navigation.goTo(navigation.page === MEMORY_PAGE ? navigation.rememberedPage(projectId) : MEMORY_PAGE)
}

// Com a aba lateral escondida, o primeiro clique a mostra e fixa o painel aberto.
function toggleFiles(): void {
  if (!shellLayout.showFilesEdgeTab) {
    shellLayout.set('showFilesEdgeTab', true)
    workspaceTree.setPinned(true)
  } else if (workspaceTree.visible) {
    workspaceTree.toggleOpen()
  } else {
    workspaceTree.setPinned(true)
  }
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
  <UiTooltip v-if="workspaceTree.available" :text="t('workspaceTree.toggleLabel')">
    <button
      type="button"
      data-testid="topbar-files-button"
      :aria-label="t('workspaceTree.toggleLabel')"
      :aria-pressed="filesShown"
      :class="[TOOL_BUTTON_CLASSES, filesShown ? TOOL_ACTIVE_CLASSES : TOOL_IDLE_CLASSES]"
      @click="toggleFiles"
    >
      <UiIcon :icon="FolderTree" :size="14" />
      <span v-if="workspaceTree.changedCount > 0" :class="[BADGE_CLASSES, 'bg-warn/20 text-warn']">{{ workspaceTree.changedCount }}</span>
    </button>
  </UiTooltip>
</template>
