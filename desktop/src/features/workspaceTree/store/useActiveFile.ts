import { ref } from 'vue'
import { openWorkspaceFileExternal, readWorkspaceFile, revealWorkspaceFile, writeWorkspaceFile, type WorkspaceFileContent } from '../workspaceTreeApi'
import { isArtifactTabKey } from './panelTabs'
import { workspaceTarget, type WorkspaceContext } from './workspaceContext'

// Conteúdo do arquivo em foco no editor: leitura, gravação e ações no sistema de arquivos.
export function useActiveFile(context: WorkspaceContext) {
  const activeFilePath = ref<string | null>(null)
  const fileData = ref<WorkspaceFileContent | null>(null)
  const fileLoading = ref(false)
  const fileSaving = ref(false)
  const fileError = ref<string | null>(null)

  function activeTarget() {
    const target = workspaceTarget(context)
    const relativePath = activeFilePath.value
    if (!target || !relativePath || isArtifactTabKey(relativePath)) return null
    return { ...target, relativePath }
  }

  // Silencioso é o recarregamento de fundo: não pisca o carregando nem apaga o arquivo por uma falha pontual.
  async function reload(silent: boolean): Promise<void> {
    const target = activeTarget()
    if (!target) return
    if (!silent) {
      fileLoading.value = true
      fileError.value = null
    }
    try {
      fileData.value = await readWorkspaceFile(target)
      fileError.value = null
    } catch (error) {
      if (!silent) {
        // Sem isso o cabeçalho segue mostrando status e diff do arquivo aberto antes.
        fileData.value = null
        fileError.value = String(error)
      }
    } finally {
      if (!silent) fileLoading.value = false
    }
  }

  async function save(content: string, afterWrite: () => Promise<void>): Promise<boolean> {
    const target = activeTarget()
    if (!target) return false
    fileSaving.value = true
    fileError.value = null
    try {
      await writeWorkspaceFile({ ...target, content })
      await Promise.all([reload(true), afterWrite()])
      return true
    } catch (error) {
      fileError.value = String(error)
      return false
    } finally {
      fileSaving.value = false
    }
  }

  function clear(): void {
    activeFilePath.value = null
    fileData.value = null
    fileError.value = null
  }

  async function openExternal(): Promise<void> {
    const target = activeTarget()
    if (target) await openWorkspaceFileExternal(target)
  }

  async function reveal(): Promise<void> {
    const target = activeTarget()
    if (target) await revealWorkspaceFile(target)
  }

  return { activeFilePath, fileData, fileLoading, fileSaving, fileError, reload, save, clear, openExternal, reveal }
}

export type ActiveFile = ReturnType<typeof useActiveFile>
