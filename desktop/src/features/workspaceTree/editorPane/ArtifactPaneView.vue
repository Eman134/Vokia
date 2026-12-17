<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { fetchArtifact, type ArtifactDocument } from '../../artifacts/artifactApi'
import ArtifactDocumentView from '../../artifacts/ArtifactDocumentView.vue'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { useProjects } from '../../projects/useProjects'
import PrototypeCanvasView from '../../prototype/PrototypeCanvasView.vue'
import { usePrototypeEditor } from '../../prototype/usePrototypeEditor'
import { useNavigation } from '../../../shell/useNavigation'
import UiButton from '../../../ui/UiButton.vue'
import { artifactTabKey } from '../store/panelTabs'
import { useWorkspaceTree } from '../useWorkspaceTree'

const props = defineProps<{ artifactId: string }>()

const { t } = useI18n()
const projects = useProjects()
const artifacts = useArtifacts()
const tree = useWorkspaceTree()
const prototypeEditor = usePrototypeEditor()
const navigation = useNavigation()

const document = ref<ArtifactDocument | null>(null)
const loading = ref(false)
const error = ref<string | null>(null)

const kindLabel = computed(() => {
  const k = document.value?.kind
  return artifacts.kinds.find((item) => item.kind === k)?.label ?? k ?? ''
})

async function load(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId || !props.artifactId) return
  loading.value = true
  error.value = null
  try {
    document.value = await fetchArtifact(projectId, props.artifactId)
  } catch (err) {
    document.value = null
    error.value = err instanceof Error ? err.message : String(err)
  } finally {
    loading.value = false
  }
}

function closeCurrent(): void {
  void tree.closeOpenFile(artifactTabKey(props.artifactId))
}

watch(() => [projects.selected?.id, props.artifactId], () => void load(), { immediate: true })
watch(() => artifacts.documents, () => {
  if (!loading.value && document.value) void load()
})
</script>

<template>
  <div data-testid="artifact-pane-view" class="flex h-full min-h-0 flex-1 flex-col bg-surface">
    <header class="flex h-10 shrink-0 items-center justify-between gap-2 border-b border-line bg-surface px-3">
      <div class="flex min-w-0 items-center gap-2">
        <span :class="document?.kind === 'prototipo' ? 'text-accent' : 'text-muted'" aria-hidden="true">
          {{ document?.kind === 'prototipo' ? '◈' : '▤' }}
        </span>
        <span class="truncate text-caption font-semibold text-ink">
          {{ document?.title ?? artifactId }}
        </span>
      </div>

      <div class="flex shrink-0 items-center gap-1">
        <button
          type="button"
          class="h-6.5 cursor-pointer rounded-sm px-2 text-caption font-medium text-muted hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          @click="tree.setEditorLayout(tree.editorLayout === 'full' ? 'split' : 'full')"
        >
          {{ tree.editorLayout === 'full' ? t('workspaceTree.splitLayout') : t('workspaceTree.fullLayout') }}
        </button>
        <button
          type="button"
          class="grid size-6.5 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
          :class="INK_FOCUS_CLASSES"
          :aria-label="t('workspaceTree.closeTab')"
          @click="closeCurrent"
        >
          ×
        </button>
      </div>
    </header>

    <div v-if="loading && !document" class="flex flex-1 items-center justify-center text-caption text-muted">
      {{ t('common.loading') }}
    </div>
    <div v-else-if="error" class="p-6 text-caption text-danger">{{ error }}</div>
    <div
      v-else-if="document && document.kind === 'prototipo' && prototypeEditor.mainDocumentId !== null"
      class="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 bg-paper p-6 text-center"
      data-testid="prototype-pane-collapsed"
    >
      <p class="max-w-xs text-caption text-muted">{{ t('prototype.openInMainNotice') }}</p>
      <UiButton variant="quiet" size="sm" data-testid="prototype-pane-open-main" @press="navigation.openArtifactDocument(document.id)">
        {{ t('prototype.openInMain') }}
      </UiButton>
    </div>
    <PrototypeCanvasView
      v-else-if="document && document.kind === 'prototipo'"
      :document="document"
      placement="panel"
      @updated="document = $event"
    />
    <div v-else-if="document" class="min-h-0 flex-1 overflow-y-auto bg-paper p-5">
      <ArtifactDocumentView :document="document" :kind-label="kindLabel" @removed="closeCurrent" />
    </div>
  </div>
</template>
