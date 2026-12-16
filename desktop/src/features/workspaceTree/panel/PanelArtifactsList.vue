<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { createArtifact } from '../../artifacts/artifactApi'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { useProjects } from '../../projects/useProjects'
import { defaultPrototypeBody } from '../../prototype/prototypeTypes'
import { artifactTabKey } from '../store/panelTabs'
import { useWorkspaceTree } from '../useWorkspaceTree'

const { t } = useI18n()
const tree = useWorkspaceTree()
const artifacts = useArtifacts()
const projects = useProjects()

const visibleArtifacts = computed(() => {
  const query = tree.filterQuery.trim().toLowerCase()
  return artifacts.documents
    .filter((item) => !item.archivedAt)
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

async function createQuickPrototype(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId) return
  const doc = await createArtifact(projectId, {
    kind: 'prototipo',
    title: t('prototype.defaultTitle'),
    summary: t('prototype.defaultSummary'),
    body: defaultPrototypeBody(),
  })
  await artifacts.load(projectId)
  await tree.openArtifact(doc.id, { compact: true })
}

onMounted(() => {
  const projectId = projects.selected?.id
  if (projectId && artifacts.documents.length === 0) void artifacts.load(projectId)
})
</script>

<template>
  <div class="flex flex-col gap-1 px-2">
    <button
      type="button"
      data-testid="panel-new-prototype"
      :class="[
        'mb-1 flex h-7 w-full cursor-pointer items-center justify-center gap-1.5 rounded-sm border border-dashed border-line bg-paper text-caption font-medium text-accent transition-colors hover:border-accent hover:bg-accent-soft',
        INK_FOCUS_CLASSES,
      ]"
      @click="createQuickPrototype"
    >
      <span>◈</span>
      <span>{{ t('prototype.newButton') }}</span>
    </button>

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
