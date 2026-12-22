import { computed, nextTick, type Ref } from 'vue'
import { useWorkspaceTree } from '../../workspaceTree/useWorkspaceTree'
import { fileToken } from '../draftTokens'
import type { ComposerDraft } from '../composer/composerTypes'

const FILE_TRIGGER = /(?:^|\s)\.\/([^\s]*)$/
const FILE_TRIGGER_PREFIX_LENGTH = 2
const MAX_FILE_MATCHES = 8

interface FileTriggerInput extends Pick<ComposerDraft, 'draft' | 'caret' | 'placeCaret'> {
  menuOpen: Ref<boolean>
}

// "./" no cursor abre a busca por arquivos do projeto: abertos, alterados no git e os já carregados na árvore.
export function useFileTrigger({ draft, caret, placeCaret, menuOpen }: FileTriggerInput) {
  const workspaceTree = useWorkspaceTree()

  const match = computed<{ start: number; query: string } | null>(() => {
    if (!workspaceTree.available || menuOpen.value) return null
    const found = FILE_TRIGGER.exec(draft.value.slice(0, caret.value))
    if (!found) return null
    const query = found[1] ?? ''
    return { start: found.index + found[0].length - query.length - FILE_TRIGGER_PREFIX_LENGTH, query }
  })

  function knownFiles(): string[] {
    const items = new Set<string>()
    for (const path of workspaceTree.openFiles) items.add(path)
    for (const entry of workspaceTree.gitEntries) items.add(entry.path)
    for (const entries of Object.values(workspaceTree.childrenByDir)) {
      for (const entry of entries) {
        if (entry.isDir) {
          items.add(entry.relativePath.endsWith('/') ? entry.relativePath : `${entry.relativePath}/`)
        } else {
          items.add(entry.relativePath)
        }
      }
    }
    items.delete('')
    items.delete('/')
    return [...items]
  }

  const matches = computed<string[]>(() => {
    const trigger = match.value
    if (!trigger) return []
    if (Object.keys(workspaceTree.childrenByDir).length === 0) void nextTick(() => workspaceTree.loadDir(''))
    const query = trigger.query.trim().toLowerCase()
    const files = knownFiles()
    return (query ? files.filter((path) => path.toLowerCase().includes(query)) : files).slice(0, MAX_FILE_MATCHES)
  })

  function choose(relativePath: string): void {
    const trigger = match.value
    if (!trigger) return
    const before = draft.value.slice(0, trigger.start)
    const token = `${fileToken(relativePath)} `
    draft.value = `${before}${token}${draft.value.slice(caret.value)}`
    caret.value = before.length + token.length
    void placeCaret(caret.value)
  }

  return { match, matches, choose }
}
