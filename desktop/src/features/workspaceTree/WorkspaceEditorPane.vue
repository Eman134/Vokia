<script setup lang="ts">
import { ExternalLink, FolderOpen } from 'lucide-vue-next'
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import EditorDiffView from './editorPane/EditorDiffView.vue'
import EditorFileHeader from './editorPane/EditorFileHeader.vue'
import EditorPreview from './editorPane/EditorPreview.vue'
import EditorSelectionPopover from './editorPane/EditorSelectionPopover.vue'
import EditorTextView from './editorPane/EditorTextView.vue'
import { formatBytes, ICON_BUTTON_CLASSES } from './editorPane/editorPaneStyle'
import { useCodeSelection } from './editorPane/useCodeSelection'
import type { EditorSession } from './editorPane/useEditorSession'
import { useWorkspaceTree } from './useWorkspaceTree'

const { session } = defineProps<{ session: EditorSession }>()

const { t } = useI18n()
const tree = useWorkspaceTree()
const body = ref<HTMLElement>()
const textView = ref<InstanceType<typeof EditorTextView>>()
const editor = computed(() => textView.value?.editor)
const selection = useCodeSelection(session, body, editor)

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
  <div class="flex min-h-0 min-w-0 flex-1 flex-col" @keydown="onKeydown">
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

      <footer class="flex shrink-0 items-center justify-between gap-2 border-t border-line bg-surface px-3 py-1">
        <p v-if="session.actionError.value" class="min-w-0 truncate text-caption text-danger" role="alert" :title="session.actionError.value">{{ session.actionError.value }}</p>
        <span v-else class="font-mono text-tiny text-muted">{{ tree.fileData ? formatBytes(tree.fileData.sizeBytes) : '' }}</span>
        <div class="flex shrink-0 items-center gap-0.5">
          <UiTooltip :text="t('workspaceTree.fileModal.reveal')">
            <button
              type="button"
              data-testid="file-modal-reveal"
              :aria-label="t('workspaceTree.fileModal.reveal')"
              :class="ICON_BUTTON_CLASSES"
              @click="session.runExternal(tree.revealActiveFile)"
            >
              <UiIcon :icon="FolderOpen" :size="13" />
            </button>
          </UiTooltip>
          <UiTooltip :text="t('workspaceTree.fileModal.openExternal')">
            <button
              type="button"
              data-testid="file-modal-open-external"
              :aria-label="t('workspaceTree.fileModal.openExternal')"
              :class="ICON_BUTTON_CLASSES"
              @click="session.runExternal(tree.openExternalActiveFile)"
            >
              <UiIcon :icon="ExternalLink" :size="13" />
            </button>
          </UiTooltip>
        </div>
      </footer>

      <EditorSelectionPopover
        v-if="selection.selection.value"
        :selection="selection.selection.value"
        @send-to-work="selection.sendToWork"
        @create-card="selection.createCard"
      />
  </div>
</template>
