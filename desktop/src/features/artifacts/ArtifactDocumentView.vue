<script setup lang="ts">
import { convertFileSrc } from '@tauri-apps/api/core'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import UiMarker from '../../ui/UiMarker.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { DEFAULT_JITTER, sketchLine } from '../../ui/sketch/sketchPath'
import { tagLabel, tagMarkerTone } from '../backlog/tags'
import { useProjects } from '../projects/useProjects'
import { agentName } from '../team/agents'
import MarkdownText from '../team/MarkdownText.vue'
import { openArtifactFile, revealArtifactFile, type ArtifactDocument } from './artifactApi'
import { WRAP_CLASSES } from './artifactCardClasses'
import { useArtifacts } from './useArtifacts'

const MARGIN_HEIGHT = 400
const MARGIN_SEED = 4
// A margem de caderno é um traço vertical que estica com a folha; o desenho cabe numa altura fixa.
const MARGIN_PATH = sketchLine(4, 0, 4, MARGIN_HEIGHT, MARGIN_SEED, DEFAULT_JITTER)
const SHEET_CLASSES =
  'relative flex min-w-0 max-w-[68ch] flex-col gap-6 rounded-sm border border-line bg-surface py-6 pr-6 pl-14 shadow-paper'
const MARGIN_CLASSES = 'pointer-events-none absolute inset-y-0 left-9 h-full w-2 overflow-visible text-danger opacity-40'
const TITLE_CLASSES = `text-card-title text-ink ${WRAP_CLASSES}`

const props = defineProps<{ document: ArtifactDocument; kindLabel: string }>()
const emit = defineEmits<{ edit: []; removed: [] }>()

const { t, locale } = useI18n()
const artifacts = useArtifacts()
const projects = useProjects()
// Uma leitura recusada deixa o checkbox marcado no navegador; trocar a chave refaz o HTML a partir do documento.
const renderKey = ref(0)
const fileActionError = ref<string | null>(null)

const VIDEO_EXTS = new Set(['mp4', 'webm', 'mov', 'm4v', 'mkv', 'avi', 'ogv'])
const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'bmp', 'avif'])
const AUDIO_EXTS = new Set(['mp3', 'wav', 'ogg', 'm4a', 'flac', 'aac'])

const fileExt = computed(() => {
  const raw = props.document.filePath ?? ''
  const dot = raw.lastIndexOf('.')
  return dot >= 0 ? raw.slice(dot + 1).toLowerCase() : ''
})
const fileKind = computed<'video' | 'image' | 'audio' | 'other' | null>(() => {
  if (!props.document.filePath) return null
  if (VIDEO_EXTS.has(fileExt.value)) return 'video'
  if (IMAGE_EXTS.has(fileExt.value)) return 'image'
  if (AUDIO_EXTS.has(fileExt.value)) return 'audio'
  return 'other'
})
const fileUrl = computed(() => (props.document.filePath ? convertFileSrc(props.document.filePath) : ''))
const fileName = computed(() => {
  const raw = props.document.filePath ?? ''
  return raw.split(/[\\/]/).filter(Boolean).pop() ?? raw
})

async function openFile(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId) return
  fileActionError.value = null
  try {
    await openArtifactFile(projectId, props.document.id)
  } catch (error) {
    fileActionError.value = error instanceof Error ? error.message : String(error)
  }
}

async function revealFile(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId) return
  fileActionError.value = null
  try {
    await revealArtifactFile(projectId, props.document.id)
  } catch (error) {
    fileActionError.value = error instanceof Error ? error.message : String(error)
  }
}

const author = computed(() => (props.document.author ? agentName(props.document.author) : t('artifacts.document.anonymousAuthor')))
const created = computed(() => new Date(props.document.createdAt).toLocaleString(locale.value))
const updated = computed(() => new Date(props.document.updatedAt).toLocaleString(locale.value))

async function toggle(index: number, done: boolean): Promise<void> {
  await artifacts.toggleCheck(props.document.id, index, done)
  renderKey.value += 1
}

async function remove(): Promise<void> {
  if (await artifacts.remove(props.document.id)) emit('removed')
}
</script>

<template>
  <article :class="SHEET_CLASSES" :aria-label="t('artifacts.document.ariaLabel', { title: document.title })">
    <svg :class="MARGIN_CLASSES" :viewBox="`0 0 8 ${MARGIN_HEIGHT}`" preserveAspectRatio="none" fill="none" stroke="currentColor" aria-hidden="true">
      <path :d="MARGIN_PATH" stroke-width="1.2" stroke-linecap="round" vector-effect="non-scaling-stroke" />
    </svg>
    <header class="flex min-w-0 flex-col gap-2">
      <p class="text-caption text-muted">{{ t('artifacts.document.breadcrumb', { kind: kindLabel }) }} · <span class="font-mono">{{ document.id }}</span></p>
      <div class="flex flex-wrap items-center gap-2.5">
        <div class="min-w-0 flex-1">
          <h3 :class="TITLE_CLASSES">{{ document.title }}</h3>
          <UiHandLine class="h-1.5 w-full max-w-40 text-graphite" />
        </div>
        <div class="flex shrink-0 flex-wrap items-center gap-2">
          <UiButton variant="quiet" size="sm" :disabled="artifacts.saving" data-testid="artifact-edit" @press="emit('edit')">
            {{ t('common.edit') }}
          </UiButton>
          <UiConfirm
            :label="t('common.delete')"
            :message="t('artifacts.document.deleteMessage')"
            :confirm-label="t('artifacts.document.deleteConfirm')"
            :busy="artifacts.saving"
            @confirm="remove"
          />
        </div>
      </div>
      <p class="text-small text-muted">{{ t('artifacts.document.meta', { author, created, updated }) }}</p>
      <p v-if="document.summary" :class="['whitespace-pre-wrap text-body text-ink', WRAP_CLASSES]">{{ document.summary }}</p>
      <div v-if="document.tags.length" class="flex flex-wrap gap-1.5">
        <UiMarker v-for="tag in document.tags" :key="tag" :tone="tagMarkerTone(tag)" class="text-meta">{{ tagLabel(tag) }}</UiMarker>
      </div>
    </header>

    <UiNotice v-if="artifacts.error" :text="artifacts.error" @close="artifacts.clearFeedback()" />
    <UiNotice v-else-if="fileActionError" :text="fileActionError" @close="fileActionError = null" />

    <section v-if="document.filePath" :aria-label="t('artifacts.document.referencedFileAria')" class="flex min-w-0 flex-col gap-3 rounded-md border border-line bg-surface-2 p-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="min-w-0 flex-1">
          <p class="truncate text-control font-medium text-ink" :title="fileName">{{ fileName }}</p>
          <p class="truncate font-mono text-tiny text-muted" :title="document.filePath">{{ document.filePath }}</p>
        </div>
        <div class="flex shrink-0 flex-wrap gap-2">
          <UiButton variant="quiet" size="sm" @press="openFile">{{ t('artifacts.document.openFile') }}</UiButton>
          <UiButton variant="quiet" size="sm" @press="revealFile">{{ t('artifacts.document.revealFile') }}</UiButton>
        </div>
      </div>
      <video v-if="fileKind === 'video'" :src="fileUrl" controls preload="metadata" class="max-h-96 w-full rounded-sm bg-ink/5" />
      <img v-else-if="fileKind === 'image'" :src="fileUrl" :alt="document.title" class="max-h-96 max-w-full rounded-sm object-contain" />
      <audio v-else-if="fileKind === 'audio'" :src="fileUrl" controls class="w-full" />
      <p v-else class="text-small text-muted">{{ t('artifacts.document.fileMissingPreview') }}</p>
    </section>

    <section :aria-label="t('artifacts.document.contentAria')" class="min-w-0">
      <MarkdownText v-if="document.body.trim()" :key="renderKey" :text="document.body" tasks @toggle="toggle" />
      <p v-else-if="!document.filePath" class="text-small text-muted">{{ t('artifacts.document.emptyBody') }}</p>
    </section>
  </article>
</template>
