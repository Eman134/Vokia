<script setup lang="ts">
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { fileExtOf, fileUrlOf, mediaKindOf } from '../artifacts/preview/artifactMedia'
import { trapFocus } from '../backlog/dialogFocus'
import MarkdownText from '../team/MarkdownText.vue'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import AudioTranscriptPanel from '../transcription/AudioTranscriptPanel.vue'
import { useWorkspaceTree } from './useWorkspaceTree'
import type { WorkspaceGitFileStatus } from './workspaceTreeApi'

type ModalTab = 'preview' | 'file' | 'diff'

const MARKDOWN_EXTS = new Set(['md', 'mdx', 'markdown'])
const HTML_EXTS = new Set(['html', 'htm', 'xhtml'])
const EXTRA_AUDIO_EXTS = new Set(['opus'])
const EXTRA_IMAGE_EXTS = new Set(['ico', 'svg'])

const { t } = useI18n()
const tree = useWorkspaceTree()

const OVERLAY_CLASSES = 'fixed inset-0 z-60 flex items-center justify-center bg-overlay p-3 sm:p-6'
const FRAME_CLASSES =
  'flex h-[min(88dvh,880px)] w-[min(1120px,96vw)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper'

const STATUS_COLORS: Record<WorkspaceGitFileStatus, string> = {
  modified: 'bg-warn/15 text-warn',
  added: 'bg-ok-soft text-ok',
  untracked: 'bg-ok-soft text-ok',
  deleted: 'bg-danger/15 text-danger',
  renamed: 'bg-accent-soft text-accent',
}

const dialog = ref<HTMLElement>()
const editorRef = ref<HTMLTextAreaElement>()
const titleId = useId()
const tab = ref<ModalTab>('file')
const editing = ref(false)
const draft = ref('')
const copied = ref(false)
const savedNotice = ref(false)
const zoomed = ref(false)
const actionError = ref<string | null>(null)
let origin: HTMLElement | null = null
let copyTimer: ReturnType<typeof setTimeout> | null = null
let savedTimer: ReturnType<typeof setTimeout> | null = null

const isOpen = computed(() => tree.activeFilePath !== null)
const ext = computed(() => fileExtOf(tree.activeFilePath ?? ''))

const previewKind = computed<'pdf' | 'video' | 'audio' | 'image' | 'html' | 'markdown' | 'document' | null>(() => {
  const path = tree.activeFilePath
  if (!path) return null
  const media = mediaKindOf(path)
  if (media === 'pdf' || media === 'video' || media === 'audio' || media === 'image') return media
  if (EXTRA_AUDIO_EXTS.has(ext.value)) return 'audio'
  if (EXTRA_IMAGE_EXTS.has(ext.value)) return 'image'
  if (HTML_EXTS.has(ext.value)) return 'html'
  if (MARKDOWN_EXTS.has(ext.value)) return 'markdown'
  if (tree.fileData?.previewMarkdown) return 'document'
  return null
})

const hasPreview = computed(() => previewKind.value !== null)
const hasTextView = computed(
  () =>
    tree.fileData !== null &&
    !tree.fileData.isBinary &&
    (!tree.fileData.tooLarge || tree.fileData.compacted),
)
const mediaUrl = computed(() => fileUrlOf(tree.fileData?.absolutePath))

const fileLines = computed(() => (tree.fileData?.content ?? '').split('\n'))
const hasUnsavedChanges = computed(
  () => editing.value && draft.value !== (tree.fileData?.content ?? ''),
)
const canEdit = computed(
  () =>
    hasTextView.value &&
    !tree.fileData?.tooLarge &&
    !tree.fileData?.compacted &&
    tree.fileData?.gitStatus !== 'deleted',
)
const hasDiff = computed(() => (tree.fileData?.diffLines.length ?? 0) > 0)
const renderedTextSource = computed(() => (editing.value ? draft.value : (tree.fileData?.content ?? '')))

let pendingDefaultTab = true

function defaultTabForOpen(): ModalTab {
  if (tree.onlyChanged && hasDiff.value) return 'diff'
  if (hasPreview.value) return 'preview'
  return 'file'
}

watch(
  () => tree.activeFilePath,
  async (next, prev) => {
    if (next !== null) {
      editing.value = false
      zoomed.value = false
      actionError.value = null
      pendingDefaultTab = true
      tab.value = defaultTabForOpen()
    }
    if (next !== null && prev === null) {
      origin = document.activeElement instanceof HTMLElement ? document.activeElement : null
      await nextTick()
      dialog.value?.focus()
    } else if (next === null && prev !== null) {
      editing.value = false
      zoomed.value = false
      actionError.value = null
      origin?.focus()
      origin = null
    }
  },
  { immediate: true },
)

watch(
  () => tree.fileData,
  (data) => {
    if (!data) return
    if (!editing.value) {
      draft.value = data.content
    }
    if (pendingDefaultTab) {
      pendingDefaultTab = false
      tab.value = defaultTabForOpen()
      return
    }
    if (tab.value === 'file' && !hasTextView.value && hasPreview.value) {
      tab.value = 'preview'
    } else if (tab.value === 'preview' && !hasPreview.value) {
      tab.value = 'file'
    } else if (tab.value === 'diff' && data.diffLines.length === 0) {
      tab.value = hasPreview.value ? 'preview' : 'file'
    }
  },
)

async function startEdit(): Promise<void> {
  if (!canEdit.value || !tree.fileData) return
  draft.value = tree.fileData.content
  tab.value = 'file'
  editing.value = true
  await nextTick()
  editorRef.value?.focus()
}

function cancelEdit(): void {
  editing.value = false
  draft.value = tree.fileData?.content ?? ''
}

async function save(): Promise<void> {
  if (!editing.value || tree.fileSaving) return
  const ok = await tree.saveActiveFile(draft.value)
  if (ok) {
    editing.value = false
    savedNotice.value = true
    if (savedTimer !== null) clearTimeout(savedTimer)
    savedTimer = setTimeout(() => {
      savedNotice.value = false
    }, 1800)
  }
}

async function copyPath(): Promise<void> {
  if (!tree.activeFilePath) return
  try {
    await navigator.clipboard.writeText(tree.activeFilePath)
    copied.value = true
    if (copyTimer !== null) clearTimeout(copyTimer)
    copyTimer = setTimeout(() => {
      copied.value = false
    }, 1500)
  } catch {
    // Sem permissão de clipboard.
  }
}

async function runExternalAction(action: () => Promise<void>): Promise<void> {
  actionError.value = null
  try {
    await action()
  } catch (error) {
    actionError.value = String(error)
  }
}

function close(): void {
  if (tree.fileSaving) return
  tree.closeFile()
}

function onOverlayClick(event: MouseEvent): void {
  if (event.target === event.currentTarget) close()
}

function onKeydown(event: KeyboardEvent): void {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's' && editing.value) {
    event.preventDefault()
    void save()
  }
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

function diffRowClass(kind: string): string {
  if (kind === 'add') return 'bg-ok-soft text-ink'
  if (kind === 'del') return 'bg-danger/10 text-ink'
  if (kind === 'hunk') return 'bg-surface-2 text-accent'
  return 'text-muted'
}

function diffPrefix(kind: string): string {
  if (kind === 'add') return '+'
  if (kind === 'del') return '−'
  if (kind === 'hunk') return '@@'
  return ' '
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="isOpen"
      :class="OVERLAY_CLASSES"
      data-testid="workspace-file-modal-overlay"
      @click.stop="onOverlayClick"
      @pointerdown.stop
      @mousedown.stop
    >
      <section
        ref="dialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        tabindex="-1"
        :class="FRAME_CLASSES"
        data-testid="workspace-file-modal"
        @keydown="onKeydown"
        @keydown.esc.stop="close"
        @keydown.tab="trapFocus($event, dialog)"
      >
        <header class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-line px-4 py-2.5">
          <div class="flex min-w-0 items-center gap-2">
            <h2 :id="titleId" class="truncate font-mono text-caption font-semibold text-ink" :title="tree.activeFilePath ?? ''">
              {{ tree.activeFilePath }}
            </h2>
            <span
              v-if="tree.fileData?.gitStatus"
              class="shrink-0 rounded-sm px-1.5 py-0.5 font-mono text-tiny font-semibold uppercase"
              :class="STATUS_COLORS[tree.fileData.gitStatus]"
            >
              {{ tree.fileData.gitStatus }}
            </span>
            <button
              type="button"
              class="shrink-0 cursor-pointer rounded-sm px-1.5 py-0.5 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink"
              @click="copyPath"
            >
              {{ copied ? t('workspaceTree.fileModal.copied') : t('workspaceTree.fileModal.copyPath') }}
            </button>
          </div>

          <div class="flex shrink-0 flex-wrap items-center gap-2">
            <div class="flex rounded-md border border-line bg-paper p-0.5 text-caption">
              <button
                v-if="hasPreview"
                type="button"
                class="cursor-pointer rounded-sm px-2.5 py-1 transition-colors"
                :class="tab === 'preview' ? 'bg-surface font-medium text-ink shadow-xs' : 'text-muted hover:text-ink'"
                data-testid="file-modal-tab-preview"
                @click="tab = 'preview'"
              >
                {{ t('workspaceTree.fileModal.previewTab') }}
              </button>
              <button
                v-if="hasTextView || !hasPreview"
                type="button"
                class="cursor-pointer rounded-sm px-2.5 py-1 transition-colors"
                :class="tab === 'file' ? 'bg-surface font-medium text-ink shadow-xs' : 'text-muted hover:text-ink'"
                data-testid="file-modal-tab-file"
                @click="tab = 'file'"
              >
                {{ t('workspaceTree.fileModal.viewTab') }}
              </button>
              <button
                v-if="hasDiff"
                type="button"
                class="flex cursor-pointer items-center gap-1.5 rounded-sm px-2.5 py-1 transition-colors"
                :class="tab === 'diff' ? 'bg-surface font-medium text-ink shadow-xs' : 'text-muted hover:text-ink'"
                data-testid="file-modal-tab-diff"
                @click="tab = 'diff'"
              >
                {{ t('workspaceTree.fileModal.diffTab') }}
                <span
                  v-if="hasDiff"
                  class="rounded-full bg-warn/15 px-1.5 font-mono text-tiny font-semibold text-warn"
                >
                  {{ tree.fileData?.diffLines.length }}
                </span>
              </button>
            </div>

            <template v-if="canEdit && tab === 'file'">
              <UiButton
                v-if="!editing"
                variant="quiet"
                size="sm"
                data-testid="file-modal-edit"
                @press="startEdit"
              >
                {{ t('workspaceTree.fileModal.edit') }}
              </UiButton>
              <template v-else>
                <UiButton
                  variant="quiet"
                  size="sm"
                  :disabled="tree.fileSaving"
                  data-testid="file-modal-cancel-edit"
                  @press="cancelEdit"
                >
                  {{ t('workspaceTree.fileModal.cancelEdit') }}
                </UiButton>
                <UiButton
                  variant="primary"
                  size="sm"
                  :disabled="tree.fileSaving || !hasUnsavedChanges"
                  data-testid="file-modal-save"
                  @press="save"
                >
                  {{ tree.fileSaving ? t('workspaceTree.fileModal.saving') : t('workspaceTree.fileModal.save') }}
                </UiButton>
              </template>
            </template>

            <span v-if="savedNotice" class="text-tiny font-medium text-ok">
              {{ t('workspaceTree.fileModal.saved') }}
            </span>

            <UiCloseButton data-testid="file-modal-close" @press="close" />
          </div>
        </header>

        <div class="min-h-0 flex-1 overflow-hidden bg-paper">
          <div v-if="tree.fileLoading" class="flex h-full items-center justify-center text-caption text-muted">
            {{ t('common.loading') }}
          </div>

          <div v-else-if="tree.fileError" class="p-6 text-caption text-danger">
            {{ tree.fileError }}
          </div>

          <template v-else-if="tree.fileData">
            <template v-if="tab === 'preview' && hasPreview">
              <div
                v-if="previewKind === 'image'"
                :class="`flex h-full items-center justify-center overflow-auto p-4 ${HIDDEN_SCROLLBAR_CLASSES}`"
                data-testid="file-modal-preview-image"
              >
                <button
                  type="button"
                  :class="zoomed ? 'cursor-zoom-out' : 'cursor-zoom-in'"
                  @click="zoomed = !zoomed"
                >
                  <img
                    :src="mediaUrl"
                    :alt="tree.activeFilePath ?? ''"
                    :class="zoomed ? 'block max-w-none' : 'mx-auto block max-h-[72dvh] max-w-full object-contain'"
                  />
                </button>
              </div>

              <div
                v-else-if="previewKind === 'video'"
                class="flex h-full items-center justify-center bg-surface-2 p-4"
                data-testid="file-modal-preview-video"
              >
                <video :src="mediaUrl" controls class="max-h-full max-w-full rounded-sm" />
              </div>

              <div
                v-else-if="previewKind === 'audio'"
                class="flex h-full flex-col items-center justify-center gap-4 p-8"
                data-testid="file-modal-preview-audio"
              >
                <audio :src="mediaUrl" controls class="w-full max-w-xl" />
                <AudioTranscriptPanel :file-path="tree.fileData?.absolutePath" :media-url="mediaUrl" />
              </div>

              <iframe
                v-else-if="previewKind === 'pdf'"
                :src="mediaUrl"
                :title="tree.activeFilePath ?? ''"
                class="h-full w-full border-0 bg-surface"
                data-testid="file-modal-preview-pdf"
              />

              <iframe
                v-else-if="previewKind === 'html'"
                :srcdoc="renderedTextSource"
                :title="tree.activeFilePath ?? ''"
                sandbox="allow-scripts"
                class="h-full w-full border-0 bg-white"
                data-testid="file-modal-preview-html"
              />

              <div
                v-else-if="previewKind === 'markdown'"
                :class="`h-full overflow-y-auto p-6 ${HIDDEN_SCROLLBAR_CLASSES}`"
                data-testid="file-modal-preview-markdown"
              >
                <MarkdownText :text="renderedTextSource" class="mx-auto max-w-4xl" />
              </div>

              <div
                v-else-if="previewKind === 'document' && tree.fileData.previewMarkdown"
                :class="`h-full overflow-y-auto p-6 ${HIDDEN_SCROLLBAR_CLASSES}`"
                data-testid="file-modal-preview-document"
              >
                <p
                  v-if="tree.fileData.compacted"
                  class="mx-auto mb-4 max-w-4xl rounded-sm border border-line bg-surface-2 px-3 py-2 text-caption text-muted"
                >
                  {{ t('workspaceTree.fileModal.compactedNotice', { size: formatBytes(tree.fileData.sizeBytes) }) }}
                </p>
                <MarkdownText :text="tree.fileData.previewMarkdown" class="mx-auto max-w-4xl" />
              </div>
            </template>

            <template v-else-if="tab === 'file'">
              <div v-if="tree.fileData.isBinary" class="flex h-full items-center justify-center p-6 text-caption text-muted">
                {{ t('workspaceTree.fileModal.binaryNotice') }}
              </div>
              <div v-else-if="tree.fileData.tooLarge && !tree.fileData.compacted" class="flex h-full items-center justify-center p-6 text-caption text-muted">
                {{ t('workspaceTree.fileModal.tooLargeNotice', { size: formatBytes(tree.fileData.sizeBytes) }) }}
              </div>
              <textarea
                v-else-if="editing"
                ref="editorRef"
                v-model="draft"
                spellcheck="false"
                data-testid="file-modal-editor"
                class="h-full w-full resize-none border-0 bg-paper p-4 font-mono text-small leading-relaxed text-ink focus:outline-none"
              />
              <div
                v-else
                :class="`h-full overflow-auto py-3 font-mono text-small leading-relaxed ${HIDDEN_SCROLLBAR_CLASSES}`"
                data-testid="file-modal-viewer"
              >
                <p
                  v-if="tree.fileData.compacted"
                  class="mx-3 mb-2 rounded-sm border border-line bg-surface-2 px-3 py-1.5 font-sans text-caption text-muted"
                >
                  {{ t('workspaceTree.fileModal.compactedNotice', { size: formatBytes(tree.fileData.sizeBytes) }) }}
                </p>
                <div
                  v-for="(line, index) in fileLines"
                  :key="index"
                  class="flex min-w-max px-3 hover:bg-hover/60"
                >
                  <span class="w-12 shrink-0 pr-4 text-right text-muted/60 select-none">{{ index + 1 }}</span>
                  <span class="whitespace-pre text-ink">{{ line }}</span>
                </div>
              </div>
            </template>

            <div
              v-else
              :class="`h-full overflow-auto py-3 font-mono text-small leading-relaxed ${HIDDEN_SCROLLBAR_CLASSES}`"
              data-testid="file-modal-diff"
            >
              <div
                v-if="!hasDiff"
                class="flex h-full items-center justify-center p-6 font-sans text-caption text-muted"
              >
                {{ t('workspaceTree.fileModal.noDiff') }}
              </div>
              <template v-else>
                <div
                  v-for="(line, index) in tree.fileData.diffLines"
                  :key="index"
                  :class="diffRowClass(line.kind)"
                  class="flex min-w-max px-3"
                >
                  <span class="w-10 shrink-0 pr-2 text-right text-muted/60 select-none">
                    {{ line.oldLine ?? '' }}
                  </span>
                  <span class="w-10 shrink-0 pr-3 text-right text-muted/60 select-none">
                    {{ line.newLine ?? '' }}
                  </span>
                  <span class="w-5 shrink-0 select-none">{{ diffPrefix(line.kind) }}</span>
                  <span class="whitespace-pre">{{ line.text }}</span>
                </div>
              </template>
            </div>
          </template>
        </div>

        <footer class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-t border-line px-4 py-2">
          <p v-if="actionError" class="text-caption text-danger" role="alert">{{ actionError }}</p>
          <span v-else class="font-mono text-tiny text-muted">
            {{ tree.fileData ? formatBytes(tree.fileData.sizeBytes) : '' }}
          </span>
          <div class="flex items-center gap-2">
            <UiButton
              variant="quiet"
              size="sm"
              data-testid="file-modal-reveal"
              @press="runExternalAction(tree.revealActiveFile)"
            >
              {{ t('workspaceTree.fileModal.reveal') }}
            </UiButton>
            <UiButton
              variant="quiet"
              size="sm"
              data-testid="file-modal-open-external"
              @press="runExternalAction(tree.openExternalActiveFile)"
            >
              {{ t('workspaceTree.fileModal.openExternal') }}
            </UiButton>
          </div>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
