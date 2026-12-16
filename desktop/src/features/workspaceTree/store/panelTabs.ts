export const ARTIFACT_TAB_PREFIX = 'artifact:'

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
