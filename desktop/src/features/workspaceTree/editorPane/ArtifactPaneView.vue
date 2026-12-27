<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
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

const props = defineProps<{ artifactId: string; projectId?: number | null }>()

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

const resolvedProjectId = computed(() => props.projectId ?? projects.selected?.id ?? null)

async function load(): Promise<void> {
  const projectId = resolvedProjectId.value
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
  void tree.closeOpenFile(artifactTabKey(props.artifactId, props.projectId))
}

watch(() => [resolvedProjectId.value, props.artifactId], () => void load(), { immediate: true })
watch(() => artifacts.documents, () => {
  if (!loading.value && document.value && artifacts.loadedProjectId === resolvedProjectId.value) void load()
})
</script>

<template>
  <div data-testid="artifact-pane-view" class="flex h-full min-h-0 flex-1 flex-col bg-surface">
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
      <UiButton variant="quiet" size="sm" data-testid="prototype-pane-open-main" @press="navigation.openArtifactDocument(document.id, resolvedProjectId)">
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
