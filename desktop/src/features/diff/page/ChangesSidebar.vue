<script setup lang="ts">
import { AlignLeft } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { fileIconSpec, splitChangedFilePath } from '../../workspaceTree/filePresentation'
import TreeContextMenu from '../../workspaceTree/panel/TreeContextMenu.vue'
import type { TreeMenuAction } from '../../workspaceTree/panel/treeMenuActions'
import { DELETED_FILE_HIDDEN_ACTIONS } from '../../workspaceTree/panel/treePanelShared'
import { useWorkspaceTree } from '../../workspaceTree/useWorkspaceTree'
import type { WorkspaceGitEntry } from '../../workspaceTree/workspaceTreeApi'
import { DIFF_STATUS_BADGE, FIELD_CLASSES, IDLE_ROW_CLASSES, ROW_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from './diffStyle'
import { useCommitSelection } from './useCommitSelection'
import type { DiffPageState } from './useDiffPage'
import { useFileListArrowKeys } from './useFileListArrowKeys'

// Na página inteira de diff o arquivo é escolhido na própria lista: abrir no painel e abas do editor não se aplicam.
const DIFF_HIDDEN_ACTIONS: readonly TreeMenuAction[] = ['open', 'openFull', 'pinTab', 'closeTab']

const props = defineProps<{
  page: DiffPageState
  flush?: boolean
  filterQuery?: string
  enableFileDrag?: boolean
}>()
const { t } = useI18n()
const { changes, git, scope } = props.page
const tree = useWorkspaceTree()
const listRoot = ref<HTMLElement>()
const fileMenu = ref<InstanceType<typeof TreeContextMenu>>()
const showDescription = ref(false)
const descriptionVisible = computed(() => showDescription.value || git.commitDescription.value.length > 0)
const someSelected = computed(() => changes.selectedForCommit.value.size > 0 && !changes.allSelected.value)
const filteredEntries = computed(() => {
  const query = props.filterQuery?.trim().toLowerCase()
  if (!query) return changes.entries.value
  return changes.entries.value.filter((entry) => entry.path.toLowerCase().includes(query))
})
const entryPaths = computed(() => filteredEntries.value.map((entry) => entry.path))
const rows = computed(() => filteredEntries.value.map((entry) => ({ entry, parts: splitChangedFilePath(entry.path), icon: fileIconSpec(entry.path), badge: DIFF_STATUS_BADGE[entry.status] })))

function selectEntry(path: string): void {
  void changes.selectFile(path)
}

const selection = useCommitSelection(changes, () => entryPaths.value)

function onRowClick(event: MouseEvent, path: string): void {
  if (props.enableFileDrag && tree.consumeSuppressedClick()) return
  if (!selection.onModifiedClick(event, path)) selectEntry(path)
}

const arrows = useFileListArrowKeys(listRoot, () => entryPaths.value, () => changes.selectedPath.value, selectEntry, selection.extendTo)

function onKeydown(event: KeyboardEvent): void {
  arrows.onKeydown(event)
  selection.onKeydown(event)
}

function openFileMenu(event: MouseEvent, entry: WorkspaceGitEntry): void {
  const baseHidden = props.flush ? [] : DIFF_HIDDEN_ACTIONS
  const hide = entry.status === 'deleted' ? [...baseHidden, ...DELETED_FILE_HIDDEN_ACTIONS] : baseHidden
  void fileMenu.value?.openAt(event, { path: entry.path, isDir: false, rootPath: scope.activeRootPath.value ?? tree.projectRoot, hide })
}

function commit(): void {
  void git.commit([...changes.selectedForCommit.value])
}
</script>

<template>
  <div v-if="!flush" class="flex shrink-0 items-center justify-between border-b border-line px-3 py-2">
    <label class="flex cursor-pointer items-center gap-2 text-caption font-medium text-muted">
      <input type="checkbox" :checked="changes.allSelected.value" :indeterminate="someSelected" class="size-3.5 cursor-pointer accent-accent" @change="changes.toggleAll" />
      <span>{{ t('diffPage.changedFiles', { count: changes.entries.value.length }) }}</span>
    </label>
  </div>
  <div ref="listRoot" role="listbox" :aria-label="t('workspaceTree.onlyChanged')" class="min-h-0 flex-1 select-none overflow-y-auto p-1.5" @keydown="onKeydown">
    <div v-if="!changes.loading.value && filteredEntries.length === 0" class="p-4 text-center text-small text-muted">
      {{ changes.entries.value.length === 0 ? t('diffPage.cleanTree') : t('workspaceTree.emptyChanged') }}
    </div>
    <div
      v-for="{ entry, parts, icon, badge } in rows"
      :key="entry.path"
      :data-file-path="entry.path"
      :class="['flex w-full items-center gap-2 rounded-md px-2 py-px text-left text-small transition-colors', entry.path === changes.selectedPath.value ? SELECTED_ROW_CLASSES : IDLE_ROW_CLASSES]"
      @contextmenu.prevent="openFileMenu($event, entry)"
    >
      <input type="checkbox" :checked="changes.selectedForCommit.value.has(entry.path)" class="size-3.5 shrink-0 cursor-pointer accent-accent" @click="selection.onCheckboxClick($event, entry.path)" />
      <button
        type="button"
        role="option"
        :aria-selected="entry.path === changes.selectedPath.value"
        data-file-row
        :data-changed-nav-item="flush ? '' : undefined"
        :data-nav-path="flush ? entry.path : undefined"
        :data-testid="flush ? `tree-changed-${entry.path}` : undefined"
        :class="['flex min-w-0 flex-1 cursor-pointer items-center gap-2 rounded-sm py-0.5 text-left', ROW_FOCUS_CLASSES]"
        :title="entry.path"
        @click="onRowClick($event, entry.path)"
        @pointerdown="enableFileDrag && tree.startFileDrag(entry.path, $event)"
      >
        <UiIcon :path="icon.path" :size="15" class="shrink-0 text-muted" />
        <span class="flex min-w-0 flex-1 items-baseline gap-1.5 overflow-hidden">
          <span :class="['flex min-w-0 max-w-full shrink-0 items-baseline', badge.nameCls]">
            <span class="min-w-0 truncate">{{ parts.stem }}</span>
            <span class="shrink-0">{{ parts.ext }}</span>
          </span>
          <span class="min-w-0 truncate text-tiny text-muted/70">{{ parts.dir }}</span>
        </span>
        <span class="w-3 shrink-0 text-center font-mono text-tiny font-semibold" :class="badge.cls">{{ badge.code }}</span>
      </button>
    </div>
  </div>

  <TreeContextMenu ref="fileMenu" @deleted="page.refreshAll" />

  <div class="flex flex-col gap-1.5 border-t border-line bg-surface-2/40 p-2" data-testid="diff-commit-box">
    <div class="flex items-center gap-1">
      <input
        v-model="git.commitSummary.value"
        type="text"
        :class="['h-8 min-w-0 flex-1', FIELD_CLASSES]"
        :placeholder="t('diffPage.commitSummaryPlaceholder')"
        @keydown.ctrl.enter.prevent="commit"
      />
      <UiTooltip :text="t('diffPage.commitDescriptionPlaceholder')">
        <button
          type="button"
          class="grid size-8 shrink-0 cursor-pointer place-items-center rounded-sm border transition-colors"
          :class="[
            INK_FOCUS_CLASSES,
            descriptionVisible ? 'border-graphite-soft bg-surface-2 text-ink' : 'border-line bg-surface text-muted hover:text-ink',
          ]"
          :aria-expanded="descriptionVisible"
          :aria-label="t('diffPage.commitDescriptionPlaceholder')"
          @click="showDescription = !showDescription"
        >
          <UiIcon :icon="AlignLeft" :size="13" />
        </button>
      </UiTooltip>
    </div>
    <textarea
      v-if="descriptionVisible"
      v-model="git.commitDescription.value"
      rows="2"
      :class="['resize-none', FIELD_CLASSES]"
      :placeholder="t('diffPage.commitDescriptionPlaceholder')"
    />
    <UiButton
      variant="primary"
      size="sm"
      class="w-full"
      :disabled="git.committing.value || !git.commitSummary.value.trim() || changes.selectedForCommit.value.size === 0"
      @press="commit"
    >
      {{
        git.committing.value
          ? t('diffPage.committing')
          : t('diffPage.commitCount', { count: changes.selectedForCommit.value.size })
      }}
    </UiButton>
  </div>
</template>
