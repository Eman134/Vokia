<script setup lang="ts">
import { computed, inject, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { isTemporaryArtifactPath } from '../../artifacts/preview/artifactMedia'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { useProjects } from '../../projects/useProjects'
import { artifactTabKey } from '../store/panelTabs'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { OPEN_ARTIFACT_CONTEXT_MENU } from './treePanelShared'

const { t } = useI18n()
const tree = useWorkspaceTree()
const artifacts = useArtifacts()
const projects = useProjects()
const openContextMenu = inject(OPEN_ARTIFACT_CONTEXT_MENU)

const visibleArtifacts = computed(() => {
  const query = tree.filterQuery.trim().toLowerCase()
  return artifacts.documents
    .filter((item) => !item.archivedAt && !isTemporaryArtifactPath(item.filePath))
    .filter((item) => !query || item.title.toLowerCase().includes(query) || item.kind.toLowerCase().includes(query))
})

function kindShortLabel(kind: string): string {
  if (kind === 'prototipo') return t('prototype.kindBadge')
  if (kind === 'especificacao') return 'Spec'
  if (kind === 'plano') return 'Plano'
  if (kind === 'checklist') return 'Check'
  if (kind === 'arquitetura') return 'Arq'
  if (kind === 'decisao') return 'Dec'
  if (kind === 'arquivo') return 'Arq.'
  return 'Doc'
}

onMounted(() => {
  const projectId = projects.selected?.id
  if (projectId && artifacts.documents.length === 0) void artifacts.load(projectId)
})
</script>

<template>
  <div class="flex flex-col gap-1 px-2">
    <p v-if="visibleArtifacts.length === 0" class="px-2 py-4 text-center text-caption text-muted">
      {{ t('workspaceTree.emptyArtifacts') }}
    </p>

    <button
      v-for="item in visibleArtifacts"
      :key="item.id"
      type="button"
      data-artifact-nav-item
      :class="[
        'group flex w-full cursor-grab items-center gap-2 rounded-sm px-2 py-1.5 text-left text-caption transition-colors active:cursor-grabbing',
        tree.activeFilePath === artifactTabKey(item.id)
          ? 'bg-accent-soft font-medium text-ink'
          : 'text-muted hover:bg-hover hover:text-ink',
        INK_FOCUS_CLASSES,
      ]"
      :title="item.title"
      @click="tree.consumeSuppressedClick() || tree.openArtifact(item.id, { compact: item.kind === 'prototipo' })"
      @pointerdown="tree.startArtifactDrag(item.id, item.title, $event)"
      @contextmenu.prevent="openContextMenu?.($event, item)"
    >
      <span :class="item.kind === 'prototipo' ? 'text-accent' : 'text-muted'" aria-hidden="true">
        {{ item.kind === 'prototipo' ? '◈' : '▤' }}
      </span>
      <span class="min-w-0 flex-1 truncate">{{ item.title }}</span>
      <span
        class="shrink-0 rounded-sm px-1.5 py-0.5 font-mono text-[10px]"
        :class="item.kind === 'prototipo' ? 'bg-accent/15 text-accent' : 'bg-surface-2 text-faint'"
      >
        {{ kindShortLabel(item.kind) }}
      </span>
    </button>
  </div>
</template>
