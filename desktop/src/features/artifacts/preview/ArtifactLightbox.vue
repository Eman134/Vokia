<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import { useNavigation } from '../../../shell/useNavigation'
import { trapFocus } from '../../backlog/dialogFocus'
import { useProjects } from '../../projects/useProjects'
import MarkdownText from '../../team/MarkdownText.vue'
import AudioTranscriptPanel from '../../transcription/AudioTranscriptPanel.vue'
import type { LinkedArtifact } from '../../team/taskCard/taskCardApi'
import { fetchArtifact, openArtifactFile, revealArtifactFile } from '../artifactApi'
import { fileUrlOf, mediaKindOf } from './artifactMedia'

const props = defineProps<{ artifact: LinkedArtifact | null }>()
const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
const projects = useProjects()
const navigation = useNavigation()

// Mesma camada do UiImageViewer: o lightbox pode abrir de dentro de modais (z-50).
const OVERLAY_CLASSES = 'fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4'
const FRAME_CLASSES =
  'relative flex max-h-full w-[min(64rem,100%)] flex-col gap-3 rounded-md border border-line bg-surface p-4 shadow-paper'
const STAGE_CLASSES = 'min-h-0 flex-1 overflow-auto rounded-sm bg-surface-2'
const MEDIA_CLASSES = 'mx-auto block max-h-[calc(100dvh-12rem)] max-w-full object-contain'

const dialog = ref<HTMLElement>()
const closeButton = ref<{ $el: HTMLElement } | null>(null)
const body = ref<string | null>(null)
const actionError = ref<string | null>(null)
const zoomed = ref(false)
let origin: HTMLElement | null = null

const kind = computed(() => mediaKindOf(props.artifact?.filePath))
const url = computed(() => fileUrlOf(props.artifact?.filePath))

watch(
  () => props.artifact,
  async (artifact, previous) => {
    if (!artifact) return
    if (!previous) origin = document.activeElement instanceof HTMLElement ? document.activeElement : null
    body.value = null
    actionError.value = null
    zoomed.value = false
    await nextTick()
    closeButton.value?.$el.focus()
    if (kind.value === null) await loadBody(artifact)
  },
)

async function loadBody(artifact: LinkedArtifact): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId) return
  try {
    body.value = (await fetchArtifact(projectId, artifact.id)).body
  } catch (error) {
    actionError.value = String(error)
  }
}

function close(): void {
  emit('close')
  origin?.focus()
  origin = null
}

function onOverlayClick(event: MouseEvent): void {
  if (event.target === event.currentTarget) close()
}

async function runFileAction(action: (projectId: number, id: string) => Promise<void>): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId || !props.artifact) return
  actionError.value = null
  try {
    await action(projectId, props.artifact.id)
  } catch (error) {
    actionError.value = String(error)
  }
}

function viewInArtifacts(): void {
  if (!props.artifact) return
  const id = props.artifact.id
  close()
  navigation.openArtifactDocument(id)
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="artifact"
      :class="OVERLAY_CLASSES"
      data-testid="artifact-lightbox"
      @click.stop="onOverlayClick"
      @pointerdown.stop
      @mousedown.stop
    >
      <section
        ref="dialog"
        role="dialog"
        aria-modal="true"
        :aria-label="artifact.title"
        tabindex="-1"
        :class="FRAME_CLASSES"
        @keydown.esc.stop="close"
        @keydown.tab="trapFocus($event, dialog)"
      >
        <header class="flex min-w-0 items-start gap-3 pr-10">
          <div class="flex min-w-0 flex-col gap-0.5">
            <h2 class="truncate text-control font-semibold text-ink">{{ artifact.title }}</h2>
            <p v-if="artifact.summary" class="line-clamp-2 text-meta text-muted">{{ artifact.summary }}</p>
          </div>
          <UiCloseButton ref="closeButton" class="absolute right-3 top-3" @press="close" />
        </header>
        <div :class="STAGE_CLASSES">
          <button
            v-if="kind === 'image'"
            type="button"
            :class="zoomed ? 'cursor-zoom-out' : 'cursor-zoom-in'"
            :aria-label="t('taskCard.artifact.zoom')"
            @click="zoomed = !zoomed"
          >
            <img :src="url" :alt="artifact.title" :class="zoomed ? 'block max-w-none' : MEDIA_CLASSES" />
          </button>
          <video v-else-if="kind === 'video'" :src="url" controls autoplay :class="MEDIA_CLASSES" />
          <div v-else-if="kind === 'audio'" class="flex flex-col items-center gap-4 p-6">
            <audio :src="url" controls autoplay class="w-full" />
            <AudioTranscriptPanel :media-url="url" />
          </div>
          <iframe v-else-if="kind === 'pdf'" :src="url" :title="artifact.title" class="h-[calc(100dvh-12rem)] w-full bg-surface" />
          <p v-else-if="kind === 'other'" class="p-6 text-caption text-muted">{{ t('taskCard.artifact.noPreview') }}</p>
          <MarkdownText v-else-if="body !== null" :text="body" class="p-4" />
          <p v-else class="p-6 text-caption text-muted">{{ t('taskCard.artifact.loading') }}</p>
        </div>
        <p v-if="actionError" class="text-caption text-danger" role="alert">{{ actionError }}</p>
        <footer class="flex flex-wrap items-center justify-end gap-2">
          <template v-if="artifact.filePath">
            <UiButton variant="quiet" size="sm" @press="runFileAction(revealArtifactFile)">
              {{ t('taskCard.artifact.reveal') }}
            </UiButton>
            <UiButton variant="quiet" size="sm" @press="runFileAction(openArtifactFile)">
              {{ t('taskCard.artifact.openExternal') }}
            </UiButton>
          </template>
          <UiButton variant="primary" size="sm" data-testid="artifact-lightbox-view" @press="viewInArtifacts">
            {{ t('taskCard.artifact.viewInArtifacts') }}
          </UiButton>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
