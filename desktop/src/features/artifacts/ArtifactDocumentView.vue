<script setup lang="ts">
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
import AudioTranscriptPanel from '../transcription/AudioTranscriptPanel.vue'
import { openArtifactFile, revealArtifactFile, savePlanMarkdown, type ArtifactDocument } from './artifactApi'
import { fileNameOf, fileUrlOf, mediaKindOf } from './preview/artifactMedia'
import { WRAP_CLASSES } from './artifactCardClasses'
import { useArtifacts } from './useArtifacts'

const MARGIN_HEIGHT = 400
const MARGIN_SEED = 4
// A margem de caderno é um traço vertical que estica com a folha; o desenho cabe numa altura fixa.
const MARGIN_PATH = sketchLine(4, 0, 4, MARGIN_HEIGHT, MARGIN_SEED, DEFAULT_JITTER)
const SHEET_CLASSES =
  'relative mx-auto flex w-full min-w-0 max-w-5xl flex-col gap-6 rounded-sm border border-line bg-surface py-6 pr-8 pl-14 shadow-paper'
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
const exportNotice = ref<string | null>(null)
const exporting = ref(false)

function artifactExportFileName(doc: ArtifactDocument): string {
  const slug = doc.title
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
  return `${slug || doc.id}.md`
}

function artifactToMarkdown(doc: ArtifactDocument): string {
  const sections: string[] = [`# ${doc.title}`]
  if (doc.summary.trim()) {
    sections.push(`> ${doc.summary.trim()}`)
  }
  if (doc.body.trim()) {
    sections.push(doc.body.trim())
  }
  return `${sections.join('\n\n')}\n`
}

async function exportDocument(): Promise<void> {
  if (exporting.value) return
  exporting.value = true
  fileActionError.value = null
  exportNotice.value = null
  try {
    const path = await savePlanMarkdown(artifactExportFileName(props.document), artifactToMarkdown(props.document))
    if (path) {
      exportNotice.value = t('artifacts.document.exportedNotice', { path })
    }
  } catch (error) {
    fileActionError.value = error instanceof Error ? error.message : String(error)
  } finally {
    exporting.value = false
  }
}

const fileKind = computed(() => mediaKindOf(props.document.filePath))
const fileUrl = computed(() => fileUrlOf(props.document.filePath))
const fileName = computed(() => fileNameOf(props.document.filePath))

async function changeGroup(event: Event): Promise<void> {
  const value = (event.target as HTMLSelectElement).value
  await artifacts.assignGroup([props.document.id], value === '' ? null : value)
}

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
          <select
            v-if="artifacts.groups.length > 0"
            :value="document.groupId ?? ''"
            :disabled="artifacts.saving"
            :aria-label="t('artifacts.editor.groupLabel')"
            data-testid="artifact-document-group"
            class="h-8 cursor-pointer rounded-md border border-line bg-surface px-2 text-small text-ink disabled:cursor-not-allowed"
            @change="changeGroup"
          >
            <option value="">{{ t('artifacts.groups.none') }}</option>
            <option v-for="group in artifacts.groups" :key="group.id" :value="group.id">
              {{ group.name }}
            </option>
          </select>
          <UiButton variant="quiet" size="sm" :disabled="artifacts.saving || exporting" data-testid="artifact-export" @press="exportDocument">
            {{ exporting ? t('artifacts.document.exporting') : t('artifacts.document.export') }}
          </UiButton>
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
    <UiNotice v-else-if="exportNotice" tone="ok" :text="exportNotice" @close="exportNotice = null" />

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
      <div v-else-if="fileKind === 'audio'" class="flex flex-col gap-3">
        <audio :src="fileUrl" controls class="w-full" />
        <AudioTranscriptPanel :file-path="document.filePath" :media-url="fileUrl" />
      </div>
      <iframe
        v-else-if="fileKind === 'pdf'"
        :src="fileUrl"
        :title="document.title"
        class="h-[32rem] w-full rounded-sm border border-line bg-surface"
      />
      <p v-else class="text-small text-muted">{{ t('artifacts.document.fileMissingPreview') }}</p>
    </section>

    <section :aria-label="t('artifacts.document.contentAria')" class="min-w-0">
      <MarkdownText v-if="document.body.trim()" :key="renderKey" :text="document.body" tasks @toggle="toggle" />
      <p v-else-if="!document.filePath" class="text-small text-muted">{{ t('artifacts.document.emptyBody') }}</p>
    </section>
  </article>
</template>
