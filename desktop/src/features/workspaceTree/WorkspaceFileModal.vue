<script setup lang="ts">
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { trapFocus } from '../backlog/dialogFocus'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { useWorkspaceTree } from './useWorkspaceTree'
import type { WorkspaceGitFileStatus } from './workspaceTreeApi'

const { t } = useI18n()
const tree = useWorkspaceTree()

const OVERLAY_CLASSES = 'fixed inset-0 z-60 flex items-center justify-center bg-overlay p-3 sm:p-6'
const FRAME_CLASSES = 'flex h-[min(88dvh,880px)] w-[min(1120px,96vw)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper'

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
const tab = ref<'file' | 'diff'>('file')
const editing = ref(false)
const draft = ref('')
const copied = ref(false)
const savedNotice = ref(false)
let origin: HTMLElement | null = null
let copyTimer: ReturnType<typeof setTimeout> | null = null
let savedTimer: ReturnType<typeof setTimeout> | null = null

const isOpen = computed(() => tree.activeFilePath !== null)
const fileLines = computed(() => (tree.fileData?.content ?? '').split('\n'))
const hasUnsavedChanges = computed(
  () => editing.value && draft.value !== (tree.fileData?.content ?? ''),
)
const canEdit = computed(
  () =>
    tree.fileData !== null &&
    !tree.fileData.isBinary &&
    !tree.fileData.tooLarge &&
    tree.fileData.gitStatus !== 'deleted',
)
const hasDiff = computed(() => (tree.fileData?.diffLines.length ?? 0) > 0)

watch(
  () => tree.activeFilePath,
  async (next, prev) => {
    if (next !== null && prev === null) {
      origin = document.activeElement instanceof HTMLElement ? document.activeElement : null
      editing.value = false
      tab.value = tree.onlyChanged ? 'diff' : 'file'
      await nextTick()
      dialog.value?.focus()
    } else if (next === null && prev !== null) {
      editing.value = false
      origin?.focus()
      origin = null
    }
  },
)

watch(
  () => tree.fileData,
  (data) => {
    if (!data) return
    if (!editing.value) {
      draft.value = data.content
    }
    if (tab.value === 'diff' && data.diffLines.length === 0 && !tree.onlyChanged) {
      tab.value = 'file'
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

          <div class="flex shrink-0 items-center gap-2">
            <div class="flex rounded-md border border-line bg-paper p-0.5 text-caption">
              <button
                type="button"
                class="cursor-pointer rounded-sm px-2.5 py-1 transition-colors"
                :class="tab === 'file' ? 'bg-surface font-medium text-ink shadow-xs' : 'text-muted hover:text-ink'"
                data-testid="file-modal-tab-file"
                @click="tab = 'file'"
              >
                {{ t('workspaceTree.fileModal.viewTab') }}
              </button>
              <button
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

          <div v-else-if="tree.fileData?.isBinary" class="flex h-full items-center justify-center p-6 text-caption text-muted">
            {{ t('workspaceTree.fileModal.binaryNotice') }}
          </div>

          <div v-else-if="tree.fileData?.tooLarge" class="flex h-full items-center justify-center p-6 text-caption text-muted">
            {{ t('workspaceTree.fileModal.tooLargeNotice', { size: formatBytes(tree.fileData.sizeBytes) }) }}
          </div>

          <template v-else-if="tree.fileData">
            <textarea
              v-if="tab === 'file' && editing"
              ref="editorRef"
              v-model="draft"
              spellcheck="false"
              data-testid="file-modal-editor"
              class="h-full w-full resize-none border-0 bg-paper p-4 font-mono text-small leading-relaxed text-ink focus:outline-none"
            />

            <div
              v-else-if="tab === 'file'"
              :class="`h-full overflow-auto py-3 font-mono text-small leading-relaxed ${HIDDEN_SCROLLBAR_CLASSES}`"
              data-testid="file-modal-viewer"
            >
              <div
                v-for="(line, index) in fileLines"
                :key="index"
                class="flex min-w-max px-3 hover:bg-hover/60"
              >
                <span class="w-12 shrink-0 pr-4 text-right text-muted/60 select-none">{{ index + 1 }}</span>
                <span class="whitespace-pre text-ink">{{ line }}</span>
              </div>
            </div>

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
                  <span class="whitespace-pre">{{ line.kind === 'hunk' ? '' : line.text }}{{ line.kind === 'hunk' ? line.text : '' }}</span>
                </div>
              </template>
            </div>
          </template>
        </div>
      </section>
    </div>
  </Teleport>
</template>
