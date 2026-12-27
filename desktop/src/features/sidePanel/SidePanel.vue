<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import DiffPage from '../diff/DiffPage.vue'
import ArtifactPaneView from '../workspaceTree/editorPane/ArtifactPaneView.vue'
import { useEditorSession } from '../workspaceTree/editorPane/useEditorSession'
import { parseArtifactTab } from '../workspaceTree/store/panelTabs'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import WorkspaceEditorPane from '../workspaceTree/WorkspaceEditorPane.vue'
import PanelLauncher from './PanelLauncher.vue'
import PanelTabBar from './PanelTabBar.vue'
import { useSidePanel } from './useSidePanel'

const { t } = useI18n()
const tree = useWorkspaceTree()
const panel = useSidePanel()
const session = useEditorSession()

const kind = computed(() => (panel.choosing || !panel.tabsShown ? null : panel.activeKind))
const artifactTab = computed(() => parseArtifactTab(tree.activeFilePath))

function setTerminalHost(element: unknown): void {
  panel.terminalHost = element instanceof HTMLElement ? element : null
}

watch(kind, (next) => next !== 'terminal' && (panel.terminalHost = null))
onBeforeUnmount(() => (panel.terminalHost = null))
</script>

<template>
  <section data-testid="workspace-editor-pane" class="flex h-full min-h-0 min-w-0 flex-1 flex-col bg-surface">
    <PanelTabBar :session="session" />

    <div v-if="tree.pendingClose" role="alertdialog" class="flex shrink-0 items-center justify-between gap-2 border-b border-line bg-surface-2 px-3 py-2" data-testid="panel-discard-confirm">
      <p class="min-w-0 truncate text-caption text-ink">{{ t('sidePanel.discardTitle', { file: tree.pendingClose }) }}</p>
      <div class="flex shrink-0 items-center gap-1.5">
        <UiButton variant="quiet" size="sm" @press="tree.cancelClose()">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="danger" size="sm" data-testid="panel-discard" @press="tree.discardFile(tree.pendingClose)">{{ t('sidePanel.discard') }}</UiButton>
      </div>
    </div>

    <PanelLauncher v-if="panel.choosing" />
    <ArtifactPaneView
      v-else-if="kind === 'artifact' && artifactTab"
      :key="tree.activeFilePath ?? artifactTab.artifactId"
      :artifact-id="artifactTab.artifactId"
      :project-id="artifactTab.projectId"
    />
    <WorkspaceEditorPane v-else-if="kind === 'file'" :session="session" />
    <div v-else-if="kind === 'terminal'" :ref="setTerminalHost" class="flex min-h-0 flex-1 flex-col" data-testid="panel-terminal-host" />
    <!-- Mantido vivo: escopo, arquivo selecionado e rascunho do comentário sobrevivem a trocar de aba. -->
    <KeepAlive>
      <div v-if="kind === 'diff'" class="@container/page flex min-h-0 min-w-0 flex-1" data-testid="panel-diff">
        <DiffPage />
      </div>
    </KeepAlive>
  </section>
</template>
