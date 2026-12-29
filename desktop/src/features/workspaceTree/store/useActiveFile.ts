import { ref } from 'vue'
import { openWorkspaceFileExternal, readWorkspaceFile, revealWorkspaceFile, writeWorkspaceFile, type WorkspaceFileContent } from '../workspaceTreeApi'
import { panelTabKind } from './panelTabs'
import { workspaceTarget, type WorkspaceContext, type WorkspaceTarget } from './workspaceContext'

// Tempo curto: o bastante para voltar a uma aba sem ver o carregando, sem guardar conteúdo velho por muito tempo.
const FILE_CACHE_TTL_MS = 30_000
const FILE_CACHE_MAX_ENTRIES = 30

interface CachedFile {
  data: WorkspaceFileContent
  storedAt: number
}

// Conteúdo do arquivo em foco no editor: leitura, gravação e ações no sistema de arquivos.
export function useActiveFile(context: WorkspaceContext, rootOf: (relativePath: string) => string) {
  const activeFilePath = ref<string | null>(null)
  const fileData = ref<WorkspaceFileContent | null>(null)
  const fileLoading = ref(false)
  const fileSaving = ref(false)
  const fileError = ref<string | null>(null)
  let loadSeq = 0
  const cache = new Map<string, CachedFile>()

  function cacheKey(target: WorkspaceTarget & { relativePath: string }): string {
    return `${target.projectId}|${target.rootPath}|${target.relativePath}`
  }

  function cachedFile(key: string): WorkspaceFileContent | null {
    const entry = cache.get(key)
    if (!entry) return null
    if (Date.now() - entry.storedAt > FILE_CACHE_TTL_MS) {
      cache.delete(key)
      return null
    }
    return entry.data
  }

  function remember(key: string, data: WorkspaceFileContent): void {
    cache.delete(key)
    cache.set(key, { data, storedAt: Date.now() })
    if (cache.size > FILE_CACHE_MAX_ENTRIES) cache.delete(cache.keys().next().value!)
  }

  function activeTarget() {
    const target = workspaceTarget(context)
    const relativePath = activeFilePath.value
    if (!target || !relativePath || panelTabKind(relativePath) !== 'file') return null
    return { ...target, rootPath: rootOf(relativePath), relativePath }
  }

  // Silencioso é o recarregamento de fundo: não pisca o carregando nem apaga o arquivo por uma falha pontual.
  // Resposta de um arquivo que já não é o ativo, ou de uma abertura superada por outra, é descartada.
  // Um arquivo lido há pouco aparece de imediato e é relido em seguida: o carregando só surge na primeira leitura.
  async function reload(silent: boolean): Promise<void> {
    const target = activeTarget()
    if (!target) {
      // Aba que não é arquivo: nada do arquivo anterior pode sobrar na tela.
      if (!silent) {
        loadSeq += 1
        fileData.value = null
        fileError.value = null
        fileLoading.value = false
      }
      return
    }
    const seq = ++loadSeq
    const isCurrent = () => activeFilePath.value === target.relativePath && seq === loadSeq
    const key = cacheKey(target)
    const cached = silent ? null : cachedFile(key)
    if (cached) {
      fileData.value = cached
      fileError.value = null
    } else if (!silent) {
      fileLoading.value = true
      fileError.value = null
    }
    try {
      const data = await readWorkspaceFile(target)
      remember(key, data)
      if (!isCurrent()) return
      // Releitura sem mudança mantém o objeto: prévia e editor não redesenham.
      if (JSON.stringify(fileData.value) !== JSON.stringify(data)) fileData.value = data
      fileError.value = null
    } catch (error) {
      if (!silent && isCurrent()) {
        // Sem isso o cabeçalho segue mostrando status e diff do arquivo aberto antes.
        fileData.value = null
        fileError.value = String(error)
      }
    } finally {
      if (seq === loadSeq && (!silent || fileLoading.value)) fileLoading.value = false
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
    loadSeq += 1
    activeFilePath.value = null
    fileData.value = null
    fileError.value = null
    fileLoading.value = false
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
