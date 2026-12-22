<script setup lang="ts">
import { FileCode, PanelLeft, Terminal } from 'lucide-vue-next'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useArtifacts } from '../features/artifacts/useArtifacts'
import { useProjects } from '../features/projects/useProjects'
import { describeTab } from '../features/sidePanel/tabDescriptor'
import { usePtyTerminals } from '../features/terminal/usePtyTerminals'
import { useWorkspaceTree } from '../features/workspaceTree/useWorkspaceTree'
import { INK_FOCUS_CLASSES } from '../ui/handDrawn'
import UiIcon from '../ui/UiIcon.vue'
import { isWorkspaceUnifiedPage, PAGE_LABELS, PROJECT_LIST_PAGE } from './railNav'
import AwakeMenu from './topBar/AwakeMenu.vue'
import ConversationBreadcrumb from './topBar/ConversationBreadcrumb.vue'
import PageBreadcrumb from './topBar/PageBreadcrumb.vue'
import ProjectBreadcrumb from './topBar/ProjectBreadcrumb.vue'
import ProjectToolButtons from './topBar/ProjectToolButtons.vue'
import TerminalWorkspaceActions from './topBar/TerminalWorkspaceActions.vue'
import { useConversationLabel } from './topBar/useConversationLabel'
import { useProjectPages } from './pagesIsland/useProjectPages'
import { useSidebarVisibility } from './sidebar/useSidebarVisibility'
import ViewSettingsMenu from './topBar/ViewSettingsMenu.vue'
import WindowControls from './topBar/WindowControls.vue'
import { useNavigation } from './useNavigation'
import { useShellLayout } from './useShellLayout'

const PRODUCT_NAME = 'Vokia'
const PAGE_TITLE_SIZE_CLASSES = 'truncate text-[clamp(0.8125rem,1.1vw,0.9375rem)]'

const { t } = useI18n()
const projects = useProjects()
const navigation = useNavigation()
const shellLayout = useShellLayout()
const sidebar = useSidebarVisibility()
const projectPages = useProjectPages()
const terminals = usePtyTerminals()
const workspaceTree = useWorkspaceTree()
const artifacts = useArtifacts()
const terminalsActive = computed(() => terminals.workspaceOpen)
const editorFullActive = computed(() => !terminalsActive.value && workspaceTree.isEditorPageActive)
const overlayPageActive = computed(() => terminalsActive.value || editorFullActive.value)
const onboarding = computed(() => navigation.page === 'onboarding')
const activeProject = computed(() => projects.selected)
const showProjectSegment = computed(
  () =>
    activeProject.value !== null &&
    (overlayPageActive.value || (isWorkspaceUnifiedPage(navigation.page) && projectPages.project !== null)),
)
const pageLabel = computed(() => {
  if (terminalsActive.value) return t('nav.terminals')
  if (editorFullActive.value) {
    const key = workspaceTree.activeFilePath
    return key ? `${describeTab(key, artifacts.documents).stem}${describeTab(key, artifacts.documents).ext}` : t('workspaceTree.editorPageTitle')
  }
  return PAGE_LABELS[navigation.page] ?? ''
})
const conversation = useConversationLabel(overlayPageActive)
</script>

<template>
  <header
    data-tauri-drag-region
    class="relative z-46 flex h-9 min-h-9 shrink-0 select-none items-center justify-between gap-2 border-b border-line bg-paper pl-3 pr-0 md:pl-4"
    data-testid="app-top-bar"
    :aria-label="t('app.topBar.aria')"
  >
    <div data-tauri-drag-region class="flex min-w-0 flex-1 items-center gap-1.5">
      <button
        v-if="!sidebar.visible"
        type="button"
        data-testid="topbar-show-rail"
        :class="`grid size-7 shrink-0 cursor-pointer place-items-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
        :title="t('app.topBar.showRail')"
        :aria-label="t('app.topBar.showRail')"
        @click="sidebar.show()"
      >
        <UiIcon :icon="PanelLeft" :size="15" />
      </button>
      <!-- Sem breadcrumb no onboarding: o seletor de página deixaria sair dele pela metade. -->
      <span v-if="onboarding" data-tauri-drag-region class="text-small font-medium tracking-tight text-muted">{{ PRODUCT_NAME }}</span>
      <nav
        v-else-if="shellLayout.showBreadcrumb"
        class="flex min-w-0 items-center gap-1 text-small"
        data-testid="project-context-bar"
        :aria-label="activeProject ? t('app.projectContextAria', { project: activeProject.name, page: pageLabel }) : pageLabel"
      >
        <template v-if="!sidebar.visible">
          <button
            type="button"
            :class="`inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-sm px-1.5 py-0.5 text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
            @click="navigation.goTo(PROJECT_LIST_PAGE)"
          >
            <span class="font-medium tracking-tight">{{ PRODUCT_NAME }}</span>
          </button>
          <span v-if="showProjectSegment && activeProject" class="text-graphite-soft" aria-hidden="true">/</span>
        </template>
        <ProjectBreadcrumb v-if="showProjectSegment && activeProject" :project="activeProject" :terminals-active="overlayPageActive" />
        <template v-if="overlayPageActive || (shellLayout.showPageTitle && pageLabel)">
          <span v-if="showProjectSegment || !sidebar.visible" class="text-graphite-soft" aria-hidden="true">/</span>
          <PageBreadcrumb v-if="!overlayPageActive" :label="pageLabel" />
          <span v-else-if="terminalsActive" class="inline-flex items-center gap-1.5 px-1.5 py-0.5 font-semibold tracking-tight text-ink">
            <UiIcon :icon="Terminal" :size="13" class="shrink-0 text-accent" />
            <span :class="PAGE_TITLE_SIZE_CLASSES">{{ t('terminal.workspace.title') }}</span>
            <span class="font-mono text-tiny font-normal text-faint">{{ t('terminal.workspace.activeCount', { count: terminals.activeCount }) }}</span>
          </span>
          <span v-else class="inline-flex min-w-0 items-center gap-1.5 px-1.5 py-0.5 font-semibold tracking-tight text-ink" data-testid="topbar-editor-page">
            <UiIcon :icon="FileCode" :size="13" class="shrink-0 text-accent" />
            <span :class="PAGE_TITLE_SIZE_CLASSES">{{ pageLabel }}</span>
          </span>
        </template>
        <ConversationBreadcrumb v-if="conversation.label.value" :label="conversation.label.value" :threads="conversation.orderedThreads.value" />
      </nav>
      <h1 v-else-if="shellLayout.showPageTitle && pageLabel" class="truncate text-[clamp(0.875rem,1.2vw,1rem)] font-semibold tracking-tight text-ink">
        {{ terminalsActive ? t('terminal.workspace.title') : pageLabel }}
      </h1>
    </div>
    <div class="flex h-full shrink-0 items-center gap-0.5">
      <TerminalWorkspaceActions v-if="terminalsActive" />
      <AwakeMenu />
      <ProjectToolButtons />
      <ViewSettingsMenu />
      <span class="mx-1 h-4 w-px bg-line" aria-hidden="true" />
      <WindowControls />
    </div>
  </header>
</template>
