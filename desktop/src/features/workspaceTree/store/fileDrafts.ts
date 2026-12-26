export interface FileDraft {
  text: string
  base: string
}

export type FileDrafts = Readonly<Record<string, FileDraft>>

// O mesmo caminho em dois worktrees são arquivos diferentes: a raiz faz parte da chave.
export function draftKey(rootPath: string, path: string): string {
  return `${rootPath}\u0001${path}`
}

export function isDraftDirty(draft: FileDraft | undefined): boolean {
  return draft !== undefined && draft.text !== draft.base
}
