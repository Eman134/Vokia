export const ARTIFACT_TAB_PREFIX = 'artifact:'
// Conteúdos do panel que não são arquivo nem artefato têm uma aba única cada.
export const DIFF_TAB_KEY = 'panel:diff'
export const TERMINAL_TAB_KEY = 'panel:terminal'

export type PanelTabKind = 'file' | 'artifact' | 'diff' | 'terminal'

export interface ArtifactTabRef {
  projectId: number | null
  artifactId: string
}

export function artifactTabKey(artifactId: string, projectId?: number | null): string {
  return projectId != null ? `${ARTIFACT_TAB_PREFIX}${projectId}:${artifactId}` : `${ARTIFACT_TAB_PREFIX}${artifactId}`
}

export function isArtifactTabKey(key: string | null | undefined): boolean {
  return typeof key === 'string' && key.startsWith(ARTIFACT_TAB_PREFIX)
}

export function parseArtifactTab(key: string | null | undefined): ArtifactTabRef | null {
  if (!isArtifactTabKey(key)) return null
  const rest = (key as string).slice(ARTIFACT_TAB_PREFIX.length)
  if (!rest) return null
  const colon = rest.indexOf(':')
  if (colon > 0) {
    const projectId = Number(rest.slice(0, colon))
    const artifactId = rest.slice(colon + 1)
    if (Number.isInteger(projectId) && projectId > 0 && artifactId) {
      return { projectId, artifactId }
    }
  }
  return { projectId: null, artifactId: rest }
}

export function parseArtifactTabId(key: string | null | undefined): string | null {
  return parseArtifactTab(key)?.artifactId ?? null
}

export function panelTabKind(key: string): PanelTabKind {
  if (isArtifactTabKey(key)) return 'artifact'
  if (key === DIFF_TAB_KEY) return 'diff'
  return key === TERMINAL_TAB_KEY ? 'terminal' : 'file'
}
