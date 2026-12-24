import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { fileExtOf } from '../../artifacts/preview/artifactMedia'
import { isDraftDirty } from '../store/fileDrafts'
import { useWorkspaceTree } from '../useWorkspaceTree'
import { previewKindOf, type EditorTabMode } from './previewKind'

const SAVED_NOTICE_MS = 1800
const COPIED_NOTICE_MS = 1500

// Estado do arquivo ativo no editor: aba (prévia, arquivo, diff), rascunho da edição e avisos passageiros.
export function useEditorSession() {
  const { t } = useI18n()
  const tree = useWorkspaceTree()
  const tab = ref<EditorTabMode>('file')
  const activeDraft = computed(() => (tree.activeFilePath ? tree.draftOf(tree.activeFilePath) : undefined))
  // Editar é ter rascunho: ele vive nas abas, então sobrevive a trocar de aba ou esconder o panel.
  const editing = computed(() => activeDraft.value !== undefined)
  const draft = computed({
    get: () => activeDraft.value?.text ?? tree.fileData?.content ?? '',
    set: (text: string) => {
      const path = tree.activeFilePath
      if (path && activeDraft.value) tree.setDraft(path, { text, base: activeDraft.value.base })
    },
  })
  const savedNotice = ref(false)
  const copied = ref(false)
  const actionError = ref<string | null>(null)
  const timers = new Map<typeof savedNotice, ReturnType<typeof setTimeout>>()
  let pendingDefaultTab = true

  const ext = computed(() => fileExtOf(tree.activeFilePath ?? ''))
  const previewKind = computed(() => previewKindOf(tree.activeFilePath, tree.fileData))
  const hasPreview = computed(() => previewKind.value !== null)
  const hasTextView = computed(() => tree.fileData !== null && !tree.fileData.isBinary && (!tree.fileData.tooLarge || tree.fileData.compacted))
  const hasDiff = computed(() => (tree.fileData?.diffLines.length ?? 0) > 0)
  const hasUnsavedChanges = computed(() => isDraftDirty(activeDraft.value))
  const canEdit = computed(
    () => hasTextView.value && !tree.fileData?.tooLarge && !tree.fileData?.compacted && tree.fileData?.gitStatus !== 'deleted',
  )
  const renderedText = computed(() => (editing.value ? draft.value : (tree.fileData?.content ?? '')))

  // Repetir o aviso reinicia a contagem, em vez de o primeiro timer apagá-lo antes da hora.
  function flash(flag: typeof savedNotice, ms: number): void {
    clearTimeout(timers.get(flag))
    flag.value = true
    timers.set(flag, setTimeout(() => (flag.value = false), ms))
  }

  // Ordem de abertura: prévia, diff, texto. Arquivo apagado não tem o que pré-visualizar, e rascunho aberto volta ao editor.
  function defaultTab(): EditorTabMode {
    if (editing.value) return 'file'
    const deleted = tree.fileData?.gitStatus === 'deleted'
    if (hasPreview.value && !(deleted && hasDiff.value)) return 'preview'
    return hasDiff.value ? 'diff' : 'file'
  }

  // Quando o conteúdo recarrega, a aba atual pode ter deixado de existir para o arquivo.
  function fallbackTab(): EditorTabMode {
    const available: Record<EditorTabMode, boolean> = { preview: hasPreview.value, diff: hasDiff.value, file: hasTextView.value }
    return available[tab.value] ? tab.value : defaultTab()
  }

  watch(
    () => tree.activeFilePath,
    () => {
      actionError.value = null
      // Reabrir o panel encontra o arquivo já carregado: a próxima recarga não pode desfazer a aba escolhida.
      pendingDefaultTab = tree.fileData?.relativePath !== tree.activeFilePath
      tab.value = defaultTab()
    },
    { immediate: true },
  )

  watch(
    () => tree.fileData,
    (data) => {
      if (!data) return
      tab.value = pendingDefaultTab ? defaultTab() : fallbackTab()
      pendingDefaultTab = false
    },
  )

  function startEdit(): boolean {
    if (!canEdit.value || !tree.fileData || !tree.activeFilePath) return false
    tree.setDraft(tree.activeFilePath, { text: tree.fileData.content, base: tree.fileData.content })
    tab.value = 'file'
    return true
  }

  function cancelEdit(): void {
    if (tree.activeFilePath) tree.setDraft(tree.activeFilePath, null)
  }

  async function save(): Promise<void> {
    if (!editing.value || tree.fileSaving) return
    const path = tree.activeFilePath
    if (!path || !(await tree.saveActiveFile(draft.value))) return
    tree.setDraft(path, null)
    flash(savedNotice, SAVED_NOTICE_MS)
  }

  async function copyText(value: string): Promise<boolean> {
    try {
      await navigator.clipboard.writeText(value)
      return true
    } catch {
      actionError.value = t('workspaceTree.fileModal.copyFailed')
      return false
    }
  }

  async function copyActivePath(): Promise<void> {
    if (tree.activeFilePath && (await copyText(tree.activeFilePath))) flash(copied, COPIED_NOTICE_MS)
  }

  async function runExternal(action: () => Promise<void>): Promise<void> {
    actionError.value = null
    try {
      await action()
    } catch (error) {
      actionError.value = String(error)
    }
  }

  onBeforeUnmount(() => timers.forEach(clearTimeout))

  return {
    tab,
    editing,
    draft,
    savedNotice,
    copied,
    actionError,
    ext,
    previewKind,
    hasPreview,
    hasTextView,
    hasDiff,
    hasUnsavedChanges,
    canEdit,
    renderedText,
    startEdit,
    cancelEdit,
    save,
    copyText,
    copyActivePath,
    runExternal,
  }
}

export type EditorSession = ReturnType<typeof useEditorSession>
