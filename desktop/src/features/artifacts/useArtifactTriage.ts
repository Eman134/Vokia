import { ref } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useFeed } from '../team/useFeed'
import { isReadableFile } from './preview/artifactMedia'
import { triageArtifact, type ArtifactDocument } from './artifactApi'

function keyOf(projectId: number, id: string): string {
  return `${projectId}:${id}`
}

// Vive fora da tela: a triagem leva um turno de modelo e continua se a pessoa sair da página.
export const useArtifactTriage = defineStore('artifact-triage', () => {
  const pending = ref<string[]>([])
  const failures = ref<Record<string, string>>({})
  const feed = useFeed()
  let queue: Promise<void> = Promise.resolve()

  function isPending(projectId: number, id: string): boolean {
    return pending.value.includes(keyOf(projectId, id))
  }

  function failureOf(projectId: number, id: string): string | undefined {
    return failures.value[keyOf(projectId, id)]
  }

  async function run(projectId: number, document: ArtifactDocument, instructions?: string): Promise<void> {
    try {
      await triageArtifact(projectId, document.id, instructions)
      feed.notify(t('artifacts.triage.done', { title: document.title }))
    } catch (error) {
      const reason = String(error)
      failures.value = { ...failures.value, [keyOf(projectId, document.id)]: reason }
      feed.notify(t('artifacts.triage.failed', { title: document.title, reason }))
    } finally {
      pending.value = pending.value.filter((key) => key !== keyOf(projectId, document.id))
    }
  }

  // Um turno por vez: soltar vários links não abre vários agentes em paralelo.
  function enqueue(projectId: number, document: ArtifactDocument, instructions?: string): void {
    if (isPending(projectId, document.id)) return
    const key = keyOf(projectId, document.id)
    pending.value = [...pending.value, key]
    delete failures.value[key]
    queue = queue.then(() => run(projectId, document, instructions))
  }

  return { isPending, failureOf, enqueue }
})

export function hasTriageContent(document: ArtifactDocument): boolean {
  return document.body.trim() !== '' || (Boolean(document.filePath) && isReadableFile(document.filePath))
}
