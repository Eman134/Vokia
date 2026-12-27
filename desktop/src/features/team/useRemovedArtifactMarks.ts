import { onMounted, watch, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useArtifactPresence } from '../artifacts/useArtifactPresence'
import { useArtifacts } from '../artifacts/useArtifacts'

const ARTIFACT_CHIP_SELECTOR = '[data-artifact-id]'
const REMOVED_CLASSES = ['line-through', 'opacity-60']
const REMOVED_ATTRIBUTE = 'removed'

// Os chips vêm de v-html: a marca de removido é aplicada no DOM a cada nova renderização ou mudança da lista de artefatos.
export function useRemovedArtifactMarks(
  root: Ref<HTMLElement | undefined>,
  html: Ref<string>,
  projectId?: Ref<number | null>,
): void {
  const { t } = useI18n()
  const artifacts = useArtifacts()
  const presence = useArtifactPresence()

  function mark(): void {
    root.value?.querySelectorAll<HTMLElement>(ARTIFACT_CHIP_SELECTOR).forEach((chip) => {
      const id = chip.dataset.artifactId ?? ''
      const removed = presence.isRemoved(id, projectId?.value)
      REMOVED_CLASSES.forEach((name) => chip.classList.toggle(name, removed))
      if (removed) chip.dataset[REMOVED_ATTRIBUTE] = 'true'
      else delete chip.dataset[REMOVED_ATTRIBUTE]
      chip.title = removed ? `${id} · ${t('artifacts.cardPreview.removed')}` : id
    })
  }

  onMounted(mark)
  watch([html, () => artifacts.documents, () => artifacts.loadedProjectId, () => projectId?.value], mark, { flush: 'post' })
}
