<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../../ui/UiIcon.vue'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { ICON_BUTTON_CLASSES, ICONS, STATUS_BADGE } from './editorPaneStyle'
import type { EditorTabMode } from './previewKind'
import type { EditorSession } from './useEditorSession'

const SEGMENT_CLASSES = 'cursor-pointer rounded-sm px-2 py-0.5 transition-colors'
const SEGMENT_ACTIVE_CLASSES = 'bg-surface font-medium text-ink shadow-xs'
const SEGMENT_IDLE_CLASSES = 'text-muted hover:text-ink'
const SAVE_BUTTON_CLASSES = 'bg-accent-soft text-accent hover:bg-accent hover:text-accent-ink'

const props = defineProps<{ session: EditorSession }>()
const emit = defineEmits<{ startEdit: [] }>()

const { t } = useI18n()
const tree = useWorkspaceTree()

const segments = computed<{ mode: EditorTabMode; label: string; visible: boolean }[]>(() => [
  { mode: 'preview', label: t('workspaceTree.fileModal.previewTab'), visible: props.session.hasPreview.value },
  { mode: 'file', label: t('workspaceTree.fileModal.viewTab'), visible: props.session.hasTextView.value || !props.session.hasPreview.value },
  { mode: 'diff', label: t('workspaceTree.fileModal.diffTab'), visible: props.session.hasDiff.value },
])
</script>

<template>
  <header class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-line bg-surface px-3 py-1.5">
    <div class="flex min-w-0 items-center gap-2">
      <span class="truncate font-mono text-tiny text-muted" :title="tree.activeFilePath ?? ''">{{ tree.activeFilePath }}</span>
      <span
        v-if="tree.fileData?.gitStatus"
        class="shrink-0 rounded-sm px-1.5 py-0.5 font-mono text-[10px] font-semibold uppercase"
        :class="STATUS_BADGE[tree.fileData.gitStatus].pillClassName"
        data-testid="editor-git-status"
      >
        {{ t(`workspaceTree.gitStatus.${tree.fileData.gitStatus}`) }}
      </span>
      <button
        type="button"
        class="shrink-0 cursor-pointer rounded-sm px-1.5 py-0.5 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink"
        @click="session.copyActivePath"
      >
        {{ session.copied.value ? t('workspaceTree.fileModal.copied') : t('workspaceTree.fileModal.copyPath') }}
      </button>
    </div>

    <div class="flex shrink-0 flex-wrap items-center gap-2">
      <div class="flex rounded-md border border-line bg-paper p-0.5 text-tiny">
        <template v-for="segment in segments" :key="segment.mode">
          <button
            v-if="segment.visible"
            type="button"
            class="flex items-center gap-1.5"
            :class="[SEGMENT_CLASSES, session.tab.value === segment.mode ? SEGMENT_ACTIVE_CLASSES : SEGMENT_IDLE_CLASSES]"
            :data-testid="`file-modal-tab-${segment.mode}`"
            @click="session.tab.value = segment.mode"
          >
            {{ segment.label }}
            <span v-if="segment.mode === 'diff'" class="rounded-full bg-warn/15 px-1.5 font-mono text-[10px] font-semibold text-warn">
              {{ tree.fileData?.diffLines.length }}
            </span>
          </button>
        </template>
      </div>

      <template v-if="session.canEdit.value && session.tab.value === 'file'">
        <button
          v-if="!session.editing.value"
          type="button"
          data-testid="file-modal-edit"
          :title="t('workspaceTree.fileModal.edit')"
          :aria-label="t('workspaceTree.fileModal.edit')"
          :class="ICON_BUTTON_CLASSES"
          @click="emit('startEdit')"
        >
          <UiIcon :path="ICONS.edit" :size="13" />
        </button>
        <template v-else>
          <button
            type="button"
            :disabled="tree.fileSaving"
            data-testid="file-modal-cancel-edit"
            :title="t('workspaceTree.fileModal.cancelEdit')"
            :aria-label="t('workspaceTree.fileModal.cancelEdit')"
            :class="ICON_BUTTON_CLASSES"
            @click="session.cancelEdit"
          >
            <UiIcon :path="ICONS.discard" :size="14" />
          </button>
          <button
            v-if="session.hasUnsavedChanges.value || tree.fileSaving"
            type="button"
            :disabled="tree.fileSaving"
            data-testid="file-modal-save"
            :title="t('workspaceTree.fileModal.save')"
            :aria-label="t('workspaceTree.fileModal.save')"
            :class="[ICON_BUTTON_CLASSES, SAVE_BUTTON_CLASSES]"
            @click="session.save"
          >
            <UiIcon :path="ICONS.save" :size="14" />
          </button>
        </template>
      </template>

      <span v-if="session.savedNotice.value" class="text-tiny font-medium text-ok">{{ t('workspaceTree.fileModal.saved') }}</span>
    </div>
  </header>
</template>
