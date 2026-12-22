import { useNavigation } from '../../shell/useNavigation'
import { useSidePanel, type DiffTarget } from './useSidePanel'

const ARTIFACTS_PAGE = 'canvas'
const DIFF_PAGE = 'diff'

// Ctrl/⌘ ou botão do meio pedem a página cheia.
export function wantsFullPage(event?: MouseEvent | null): boolean {
  return !!event && (event.ctrlKey || event.metaKey || event.button === 1)
}

// Quem cita um conteúdo abre por aqui: no panel, ao lado do que se está lendo, ou na página dele.
export function useOpenTarget() {
  const navigation = useNavigation()
  const panel = useSidePanel()

  function artifact(artifactId: string, event?: MouseEvent | null): void {
    if (wantsFullPage(event) || navigation.page === ARTIFACTS_PAGE) return navigation.openArtifactDocument(artifactId)
    void panel.openArtifact(artifactId)
  }

  function diff(target: DiffTarget, event?: MouseEvent | null): void {
    if (wantsFullPage(event) || navigation.page === DIFF_PAGE) return navigation.openDiff(target)
    void panel.openDiff(target)
  }

  return { artifact, diff }
}
