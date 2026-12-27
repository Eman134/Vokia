<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { useFeed } from '../../team/useFeed'
import { panelTabKind, parseArtifactTab } from '../store/panelTabs'
import { useWorkspaceTree } from '../useWorkspaceTree'
import type { EditorSession } from './useEditorSession'
import { useDismiss } from '../../../ui/useDismiss'

export interface TabMenuAnchor {
  path: string
  x: number
  y: number
}

type TabMenuAction = 'close' | 'closeOthers' | 'closeRight' | 'closeLeft' | 'closeSaved' | 'closeAll' | 'keep' | 'pin' | 'copyPath' | 'copyRelative' | 'reveal' | 'copyMention'

const ITEM_CLASSES =
  'flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-ink transition-colors hover:bg-hover disabled:cursor-not-allowed disabled:opacity-40'

const props = defineProps<{ anchor: TabMenuAnchor; session: EditorSession }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const tree = useWorkspaceTree()
const artifacts = useArtifacts()
const feed = useFeed()
const root = ref<HTMLElement>()

const kind = computed(() => panelTabKind(props.anchor.path))
const index = computed(() => tree.openFiles.indexOf(props.anchor.path))
const pinned = computed(() => tree.pinnedFiles.has(props.anchor.path))
const isPreview = computed(() => tree.previewFilePath === props.anchor.path)

const groups = computed<{ action: TabMenuAction; label: string; disabled?: boolean }[][]>(() => {
  const result: { action: TabMenuAction; label: string; disabled?: boolean }[][] = [
    [
      { action: 'close', label: t('workspaceTree.tabMenu.close') },
      { action: 'closeOthers', label: t('workspaceTree.tabMenu.closeOthers'), disabled: tree.openFiles.length <= 1 },
      { action: 'closeRight', label: t('workspaceTree.tabMenu.closeRight'), disabled: index.value === -1 || index.value >= tree.openFiles.length - 1 },
      { action: 'closeLeft', label: t('workspaceTree.tabMenu.closeLeft'), disabled: index.value <= 0 },
      { action: 'closeSaved', label: t('workspaceTree.tabMenu.closeSaved') },
      { action: 'closeAll', label: t('workspaceTree.tabMenu.closeAll') },
    ],
    [
      { action: 'keep', label: t('workspaceTree.tabMenu.keep'), disabled: !isPreview.value },
      { action: 'pin', label: pinned.value ? t('workspaceTree.tabMenu.unpin') : t('workspaceTree.tabMenu.pin') },
    ],
  ]

  if (kind.value === 'file') {
    result.push([
      { action: 'copyPath', label: t('workspaceTree.tabMenu.copyPath') },
      { action: 'copyRelative', label: t('workspaceTree.tabMenu.copyRelativePath') },
      { action: 'reveal', label: t('workspaceTree.tabMenu.reveal') },
    ])
  } else if (kind.value === 'artifact') {
    result.push([{ action: 'copyMention', label: t('artifacts.contextMenu.copyMention') }])
  }

  return result
})

async function copyArtifactMention(path: string): Promise<void> {
  const ref = parseArtifactTab(path)
  const id = ref?.artifactId ?? path
  const sameProject = ref?.projectId == null || artifacts.loadedProjectId == null || ref.projectId === artifacts.loadedProjectId
  const doc = sameProject ? artifacts.documents.find((item) => item.id === id) : undefined
  const title = doc?.title ?? id
  if (await props.session.copyText(`[${title}](artifact:${id})`)) feed.notify(t('artifacts.contextMenu.mentionCopied'))
}

const ACTIONS: Record<TabMenuAction, (path: string) => Promise<unknown> | void> = {
  close: (path) => tree.closeOpenFile(path),
  closeOthers: (path) => tree.closeOtherFiles(path),
  closeRight: (path) => tree.closeFilesToRight(path),
  closeLeft: (path) => tree.closeFilesToLeft(path),
  closeSaved: () => tree.closeSavedFiles(),
  closeAll: () => tree.closeAllFiles(),
  keep: (path) => tree.keepFileOpen(path),
  pin: (path) => tree.togglePinTab(path),
  copyPath: (path) => props.session.copyText(tree.absolutePathOf(path)),
  copyRelative: (path) => props.session.copyText(path),
  reveal: (path) => props.session.runExternal(() => tree.revealPath(path)),
  copyMention: (path) => copyArtifactMention(path),
}

async function run(action: TabMenuAction): Promise<void> {
  const path = props.anchor.path
  emit('close')
  await ACTIONS[action](path)
}

useDismiss({
  active: () => true,
  roots: () => [root.value],
  onOutside: () => emit('close'),
  onEscape: () => emit('close'),
})
</script>

<template>
  <Teleport to="body">
    <div
      ref="root"
      role="menu"
      data-testid="editor-tab-context-menu"
      :style="{ left: `${anchor.x}px`, top: `${anchor.y}px` }"
      class="fixed z-60 flex w-52 flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 text-small shadow-paper"
    >
      <template v-for="(group, groupIndex) in groups" :key="groupIndex">
        <div v-if="groupIndex > 0" class="my-1 h-px bg-line" aria-hidden="true" />
        <button
          v-for="item in group"
          :key="item.action"
          type="button"
          role="menuitem"
          :disabled="item.disabled"
          :class="ITEM_CLASSES"
          @click="run(item.action)"
        >
          {{ item.label }}
        </button>
      </template>
    </div>
  </Teleport>
</template>
