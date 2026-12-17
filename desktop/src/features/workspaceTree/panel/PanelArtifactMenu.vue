<script setup lang="ts">
import { ref } from 'vue'
import type { ArtifactDocument, ArtifactSummary } from '../../artifacts/artifactApi'
import ArtifactContextMenu from '../../artifacts/ArtifactContextMenu.vue'
import ArtifactEditorDialog from '../../artifacts/ArtifactEditorDialog.vue'
import { DOCUMENT_SOURCE, type CatalogEntry } from '../../artifacts/page/catalogEntry'
import { isImageArtifact } from '../../artifacts/preview/artifactMedia'
import { useArtifactContextActions } from '../../artifacts/page/useArtifactContextActions'
import { artifactTabKey } from '../store/panelTabs'
import { useWorkspaceTree } from '../useWorkspaceTree'

const PROTOTYPE_KIND = 'prototipo'

const tree = useWorkspaceTree()
const editing = ref<ArtifactDocument | null>(null)

const actions = useArtifactContextActions({
  openEntry: (entry) => void tree.openArtifact(entry.id, { compact: entry.document?.kind === PROTOTYPE_KIND }),
  closeIfOpen: (...ids) => ids.forEach((id) => void tree.closeOpenFile(artifactTabKey(id))),
  edit: (document) => (editing.value = document),
})

function entryOf(document: ArtifactSummary): CatalogEntry {
  return {
    key: `${DOCUMENT_SOURCE}:${document.id}`,
    id: document.id,
    title: document.title,
    summary: document.summary,
    updatedAt: document.updatedAt,
    archivedAt: document.archivedAt ?? null,
    document,
  }
}

defineExpose({ openAt: (event: MouseEvent, document: ArtifactSummary) => actions.openAt(event, entryOf(document)) })
</script>

<template>
  <ArtifactContextMenu
    v-if="actions.menu.value"
    :x="actions.menu.value.x"
    :y="actions.menu.value.y"
    :can-edit="Boolean(actions.menu.value.entry.document) && !isImageArtifact(actions.menu.value.entry.document?.filePath)"
    :archived="Boolean(actions.menu.value.entry.archivedAt)"
    @close="actions.close"
    @open="actions.open"
    @copy-mention="actions.copyMention"
    @edit="actions.edit"
    @export="actions.exportMarkdown"
    @archive="actions.toggleArchived"
    @delete="actions.remove"
  />
  <ArtifactEditorDialog v-if="editing" :document="editing" @close="editing = null" @saved="editing = null" />
</template>
