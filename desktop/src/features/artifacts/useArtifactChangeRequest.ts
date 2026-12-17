import { useI18n } from 'vue-i18n'
import { useProjects } from '../projects/useProjects'
import { artifactToken } from '../team/artifactToken'
import { composerDraftKey, useConversationDrafts } from '../team/useConversationDrafts'
import { useFeed } from '../team/useFeed'

// A barra de ação recebe o começo do pedido e a pessoa completa o que quer mudar.
export function useArtifactChangeRequest() {
  const { t } = useI18n()
  const projects = useProjects()
  const feed = useFeed()
  const drafts = useConversationDrafts()

  function requestChange(document: { id: string }): void {
    drafts.prefill(composerDraftKey('bar', projects.selected?.id ?? null, feed.screen), t('artifacts.document.requestChangeDraft', { link: artifactToken(document.id) }))
  }

  return { requestChange }
}
