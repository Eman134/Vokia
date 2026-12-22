export const ARTIFACT_TAB_PREFIX = 'artifact:'
// Conteúdos do panel que não são arquivo nem artefato têm uma aba única cada.
export const DIFF_TAB_KEY = 'panel:diff'
export const TERMINAL_TAB_KEY = 'panel:terminal'

export type PanelTabKind = 'file' | 'artifact' | 'diff' | 'terminal'

export function artifactTabKey(artifactId: string): string {
  return `${ARTIFACT_TAB_PREFIX}${artifactId}`
}

export function isArtifactTabKey(key: string | null | undefined): boolean {
  return typeof key === 'string' && key.startsWith(ARTIFACT_TAB_PREFIX)
}

export function parseArtifactTabId(key: string | null | undefined): string | null {
  if (!isArtifactTabKey(key)) return null
  return (key as string).slice(ARTIFACT_TAB_PREFIX.length) || null
}

export function panelTabKind(key: string): PanelTabKind {
  if (isArtifactTabKey(key)) return 'artifact'
  if (key === DIFF_TAB_KEY) return 'diff'
  return key === TERMINAL_TAB_KEY ? 'terminal' : 'file'
}
