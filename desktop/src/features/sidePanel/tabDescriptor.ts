import { i18n } from '../../i18n'
import type { ArtifactSummary } from '../artifacts/artifactApi'
import { fileIconSpec, splitFileName } from '../workspaceTree/filePresentation'
import { panelTabKind, parseArtifactTab, type PanelTabKind } from '../workspaceTree/store/panelTabs'

export interface TabDescriptor {
  kind: PanelTabKind
  // Nome e extensão separados para a extensão nunca ser cortada.
  stem: string
  ext: string
  title: string
  iconPath: string
  iconClass: string
}

const DIFF_ICON = 'M5 3v10M3 5l2-2 2 2M11 13V3M9 11l2 2 2-2'
const TERMINAL_ICON = 'M2 3h12v10H2zM4.5 6l2 2-2 2M8 10.5h3'
const DOCUMENT_ICON = 'M4 2.5h5.5L12 5v8.5H4zM6 8h4M6 10.5h4'
const PROTOTYPE_ICON = 'M8 2l6 6-6 6-6-6z'
const PROTOTYPE_KIND = 'prototipo'

export function describeTab(key: string, artifacts: readonly ArtifactSummary[], loadedProjectId?: number | null): TabDescriptor {
  const kind = panelTabKind(key)
  const { t } = i18n.global
  if (kind === 'file') {
    const { stem, ext } = splitFileName(key)
    const icon = fileIconSpec(key)
    return { kind, stem, ext, title: key, iconPath: icon.path, iconClass: icon.colorClass }
  }
  if (kind === 'artifact') {
    const ref = parseArtifactTab(key)
    const id = ref?.artifactId ?? key
    const sameProject = ref?.projectId == null || loadedProjectId == null || ref.projectId === loadedProjectId
    const document = sameProject ? artifacts.find((item) => item.id === id) : undefined
    const prototype = document?.kind === PROTOTYPE_KIND
    const title = document?.title ?? id
    return { kind, stem: title, ext: '', title, iconPath: prototype ? PROTOTYPE_ICON : DOCUMENT_ICON, iconClass: prototype ? 'text-accent' : 'text-muted' }
  }
  const title = t(kind === 'diff' ? 'sidePanel.diff' : 'sidePanel.terminal')
  return { kind, stem: title, ext: '', title, iconPath: kind === 'diff' ? DIFF_ICON : TERMINAL_ICON, iconClass: 'text-muted' }
}
