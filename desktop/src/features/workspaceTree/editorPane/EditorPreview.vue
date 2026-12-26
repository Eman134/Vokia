<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../../ui/pageLayout'
import { fileUrlOf } from '../../artifacts/preview/artifactMedia'
import MarkdownText from '../../team/MarkdownText.vue'
import AudioTranscriptPanel from '../../transcription/AudioTranscriptPanel.vue'
import type { WorkspaceFileContent } from '../workspaceTreeApi'
import { formatBytes } from './editorPaneStyle'
import type { PreviewKind } from './previewKind'

const SCROLL_PAGE_CLASSES = `h-full overflow-y-auto p-6 ${HIDDEN_SCROLLBAR_CLASSES}`

const props = defineProps<{ kind: PreviewKind; file: WorkspaceFileContent; path: string; text: string }>()

const { t } = useI18n()
const zoomed = ref(false)
const mediaUrl = computed(() => fileUrlOf(props.file.absolutePath))

watch(() => props.path, () => (zoomed.value = false))
</script>

<template>
  <div v-if="kind === 'image'" :class="`flex h-full items-center justify-center overflow-auto p-4 ${HIDDEN_SCROLLBAR_CLASSES}`" data-testid="file-modal-preview-image">
    <button type="button" :class="zoomed ? 'cursor-zoom-out' : 'cursor-zoom-in'" @click="zoomed = !zoomed">
      <img :src="mediaUrl" :alt="path" :class="zoomed ? 'block max-w-none' : 'mx-auto block max-h-[72dvh] max-w-full object-contain'" />
    </button>
  </div>

  <div v-else-if="kind === 'video'" class="flex h-full items-center justify-center bg-surface-2 p-4" data-testid="file-modal-preview-video">
    <video :src="mediaUrl" controls class="max-h-full max-w-full rounded-sm" />
  </div>

  <div v-else-if="kind === 'audio'" class="flex h-full flex-col items-center justify-center gap-4 p-8" data-testid="file-modal-preview-audio">
    <audio :src="mediaUrl" controls class="w-full max-w-xl" />
    <AudioTranscriptPanel :file-path="file.absolutePath" :media-url="mediaUrl" />
  </div>

  <iframe v-else-if="kind === 'pdf'" :src="mediaUrl" :title="path" class="h-full w-full border-0 bg-surface" data-testid="file-modal-preview-pdf" />

  <!-- Página HTML do projeto conta com o fundo branco padrão do navegador, em qualquer tema do app. -->
  <iframe
    v-else-if="kind === 'html'"
    :srcdoc="text"
    :title="path"
    sandbox="allow-scripts"
    class="h-full w-full border-0 bg-[#ffffff]"
    data-testid="file-modal-preview-html"
  />

  <div v-else-if="kind === 'markdown'" :class="SCROLL_PAGE_CLASSES" data-testid="file-modal-preview-markdown">
    <MarkdownText :text="text" :base-path="file.absolutePath" github-html class="mx-auto max-w-4xl" />
  </div>

  <div v-else-if="kind === 'document' && file.previewMarkdown" :class="SCROLL_PAGE_CLASSES" data-testid="file-modal-preview-document">
    <p v-if="file.compacted" class="mx-auto mb-4 max-w-4xl rounded-sm border border-line bg-surface-2 px-3 py-2 text-caption text-muted">
      {{ t('workspaceTree.fileModal.compactedNotice', { size: formatBytes(file.sizeBytes) }) }}
    </p>
    <MarkdownText :text="file.previewMarkdown" class="mx-auto max-w-4xl" />
  </div>
</template>
