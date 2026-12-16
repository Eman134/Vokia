<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import ArtifactPaneView from './editorPane/ArtifactPaneView.vue'
import EditorDiffView from './editorPane/EditorDiffView.vue'
import EditorFileHeader from './editorPane/EditorFileHeader.vue'
import EditorPreview from './editorPane/EditorPreview.vue'
import EditorSelectionPopover from './editorPane/EditorSelectionPopover.vue'
import EditorTabBar from './editorPane/EditorTabBar.vue'
import EditorTextView from './editorPane/EditorTextView.vue'
import { formatBytes } from './editorPane/editorPaneStyle'
import { useCodeSelection } from './editorPane/useCodeSelection'
import { useEditorSession } from './editorPane/useEditorSession'
import { parseArtifactTabId } from './store/panelTabs'
import { useWorkspaceTree } from './useWorkspaceTree'

const { t } = useI18n()
const tree = useWorkspaceTree()
const session = useEditorSession()
const body = ref<HTMLElement>()
const textView = ref<InstanceType<typeof EditorTextView>>()
const editor = computed(() => textView.value?.editor)
const selection = useCodeSelection(session, body, editor)

const isVisible = computed(() => tree.openFiles.length > 0 && (tree.editorLayout === 'split' || tree.editorLayout === 'full'))
const activeArtifactId = computed(() => parseArtifactTabId(tree.activeFilePath))

async function startEdit(): Promise<void> {
  if (!session.startEdit()) return
  await nextTick()
  editor.value?.focus()
}

function onKeydown(event: KeyboardEvent): void {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's' && session.editing.value) {
    event.preventDefault()
    void session.save()
  }
}
</script>

<template>
  <section v-if="isVisible" data-testid="workspace-editor-pane" class="flex h-full min-h-0 min-w-0 flex-1 flex-col bg-surface" @keydown="onKeydown">
    <ArtifactPaneView v-if="activeArtifactId" :artifact-id="activeArtifactId" />
    <template v-else>
      <EditorTabBar :session="session" />
      <EditorFileHeader :session="session" @start-edit="startEdit" />

      <div ref="body" class="min-h-0 flex-1 overflow-hidden bg-paper" @mouseup="selection.capture" @keyup="selection.capture">
        <div v-if="tree.fileLoading" class="flex h-full items-center justify-center text-caption text-muted">{{ t('common.loading') }}</div>
        <div v-else-if="tree.fileError" class="p-6 text-caption text-danger">{{ tree.fileError }}</div>
        <template v-else-if="tree.fileData">
          <EditorPreview
            v-if="session.tab.value === 'preview' && session.previewKind.value"
            :kind="session.previewKind.value"
            :file="tree.fileData"
            :path="tree.activeFilePath ?? ''"
            :text="session.renderedText.value"
          />
          <EditorTextView v-else-if="session.tab.value === 'file'" ref="textView" :file="tree.fileData" :session="session" />
          <EditorDiffView v-else :lines="tree.fileData.diffLines" />
        </template>
      </div>

      <footer class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-t border-line bg-surface px-3 py-1.5">
        <p v-if="session.actionError.value" class="text-caption text-danger" role="alert">{{ session.actionError.value }}</p>
        <span v-else class="font-mono text-tiny text-muted">{{ tree.fileData ? formatBytes(tree.fileData.sizeBytes) : '' }}</span>
        <div class="flex items-center gap-2">
          <UiButton variant="quiet" size="sm" data-testid="file-modal-reveal" @press="session.runExternal(tree.revealActiveFile)">
            {{ t('workspaceTree.fileModal.reveal') }}
          </UiButton>
          <UiButton variant="quiet" size="sm" data-testid="file-modal-open-external" @press="session.runExternal(tree.openExternalActiveFile)">
            {{ t('workspaceTree.fileModal.openExternal') }}
          </UiButton>
        </div>
      </footer>

      <EditorSelectionPopover
        v-if="selection.selection.value"
        :selection="selection.selection.value"
        @send-to-work="selection.sendToWork"
        @create-card="selection.createCard"
      />
    </template>
  </section>
</template>
