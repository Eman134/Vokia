<script setup lang="ts">
import { RotateCcw } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import { splitChangedFilePath } from '../../workspaceTree/filePresentation'
import TreeContextMenu from '../../workspaceTree/panel/TreeContextMenu.vue'
import type { TreeMenuAction } from '../../workspaceTree/panel/treeMenuActions'
import { DELETED_FILE_HIDDEN_ACTIONS } from '../../workspaceTree/panel/treePanelShared'
import { useWorkspaceTree } from '../../workspaceTree/useWorkspaceTree'
import type { WorkspaceGitEntry } from '../../workspaceTree/workspaceTreeApi'
import { DIFF_STATUS_BADGE, FIELD_CLASSES, IDLE_ROW_CLASSES, SELECTED_ROW_CLASSES } from './diffStyle'
import type { DiffPageState } from './useDiffPage'
import { useFileListArrowKeys } from './useFileListArrowKeys'

// Sem branch conhecida o commit vai para o HEAD destacado; é nome do git, não texto traduzível.
const DETACHED_BRANCH = 'HEAD'
// Aqui o arquivo é escolhido na própria lista: abrir no painel e abas do editor não se aplicam.
const DIFF_HIDDEN_ACTIONS: readonly TreeMenuAction[] = ['open', 'openFull', 'pinTab', 'closeTab']

const props = defineProps<{ page: DiffPageState }>()
const { t } = useI18n()
const { changes, git, scope } = props.page
const tree = useWorkspaceTree()
const listRoot = ref<HTMLElement>()
const fileMenu = ref<InstanceType<typeof TreeContextMenu>>()
const entryPaths = computed(() => changes.entries.value.map((entry) => entry.path))
const { onKeydown } = useFileListArrowKeys(listRoot, () => entryPaths.value, () => changes.selectedPath.value, (path) => void changes.selectFile(path))

function openFileMenu(event: MouseEvent, entry: WorkspaceGitEntry): void {
  const hide = entry.status === 'deleted' ? [...DIFF_HIDDEN_ACTIONS, ...DELETED_FILE_HIDDEN_ACTIONS] : DIFF_HIDDEN_ACTIONS
  void fileMenu.value?.openAt(event, { path: entry.path, isDir: false, rootPath: scope.activeRootPath.value ?? tree.projectRoot, hide })
}

function commit(): void {
  void git.commit([...changes.selectedForCommit.value])
}
</script>

<template>
  <div class="flex items-center justify-between border-b border-line px-3 py-2">
    <label class="flex cursor-pointer items-center gap-2 text-caption font-medium text-muted">
      <input type="checkbox" :checked="changes.allSelected.value" class="accent-accent" @change="changes.toggleAll" />
      <span>{{ t('diffPage.changedFiles', { count: changes.entries.value.length }) }}</span>
    </label>
  </div>
  <div ref="listRoot" class="flex-1 overflow-y-auto p-1.5" @keydown="onKeydown">
    <div v-if="!changes.loading.value && changes.entries.value.length === 0" class="p-4 text-center text-small text-muted">{{ t('diffPage.cleanTree') }}</div>
    <div
      v-for="entry in changes.entries.value"
      :key="entry.path"
      :class="['flex w-full items-center gap-1.5 rounded-sm px-2 py-1 text-left text-small transition-colors', entry.path === changes.selectedPath.value ? SELECTED_ROW_CLASSES : IDLE_ROW_CLASSES]"
      @contextmenu.prevent="openFileMenu($event, entry)"
    >
      <input type="checkbox" :checked="changes.selectedForCommit.value.has(entry.path)" class="shrink-0 accent-accent" @change="changes.toggleFile(entry.path)" />
      <button type="button" data-file-row :class="['flex min-w-0 flex-1 cursor-pointer items-center gap-2 py-0.5 text-left', INK_FOCUS_CLASSES]" @click="changes.selectFile(entry.path)">
        <span class="grid size-5 shrink-0 place-items-center rounded-sm font-mono text-tiny font-semibold" :class="DIFF_STATUS_BADGE[entry.status].cls">
          {{ DIFF_STATUS_BADGE[entry.status].code }}
        </span>
        <span class="flex min-w-0 flex-1 items-baseline gap-1.5 overflow-hidden" :title="entry.path">
          <span class="flex min-w-0 max-w-full shrink-0 items-baseline font-mono text-small">
            <span class="min-w-0 truncate">{{ splitChangedFilePath(entry.path).stem }}</span>
            <span class="shrink-0">{{ splitChangedFilePath(entry.path).ext }}</span>
          </span>
          <span class="min-w-0 truncate text-tiny text-muted">{{ splitChangedFilePath(entry.path).dir }}</span>
        </span>
      </button>
    </div>
  </div>

  <TreeContextMenu ref="fileMenu" @deleted="page.refreshAll" />

  <div class="flex flex-col gap-2 border-t border-line bg-surface-2/50 p-2.5" data-testid="diff-commit-box">
    <input
      v-model="git.commitSummary.value"
      type="text"
      :class="FIELD_CLASSES"
      :placeholder="t('diffPage.commitSummaryPlaceholder')"
      @keydown.ctrl.enter.prevent="commit"
    />
    <textarea v-model="git.commitDescription.value" rows="2" :class="['resize-none', FIELD_CLASSES]" :placeholder="t('diffPage.commitDescriptionPlaceholder')" />
    <UiButton
      variant="primary"
      size="sm"
      :disabled="git.committing.value || !git.commitSummary.value.trim() || changes.selectedForCommit.value.size === 0"
      @press="commit"
    >
      {{
        git.committing.value
          ? t('diffPage.committing')
          : t('diffPage.commitToBranch', { count: changes.selectedForCommit.value.size, branch: changes.branch.value || DETACHED_BRANCH })
      }}
    </UiButton>
    <div v-if="git.summary.value?.lastCommit" class="flex items-center justify-between gap-2 border-t border-line/60 pt-2 text-tiny text-muted">
      <span class="min-w-0 truncate" :title="git.summary.value.lastCommit.summary">{{ git.summary.value.lastCommit.summary }}</span>
      <UiButton variant="quiet" size="sm" :disabled="git.committing.value" @press="git.undoLastCommit">
        <UiIcon :icon="RotateCcw" :size="12" />
        {{ t('diffPage.undoCommit') }}
      </UiButton>
    </div>
  </div>
</template>
