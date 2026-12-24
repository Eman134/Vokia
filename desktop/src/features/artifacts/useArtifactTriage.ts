import { ref } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useFeed } from '../team/useFeed'
import { isReadableFile } from './preview/artifactMedia'
import { ARTIFACT_TRIAGE_OPEN_SETTING_KEY, saveSetting } from '../settings/settingsApi'
import { fetchArtifactTriageAccess, triageArtifact, type ArtifactDocument } from './artifactApi'

interface TriageConsent {
  provider: string
  answer: (accepted: boolean) => void
}

function keyOf(projectId: number, id: string): string {
  return `${projectId}:${id}`
}

// Vive fora da tela: a triagem leva um turno de modelo e continua se a pessoa sair da página.
export const useArtifactTriage = defineStore('artifact-triage', () => {
  const pending = ref<string[]>([])
  const failures = ref<Record<string, string>>({})
  const consent = ref<TriageConsent | null>(null)
  const feed = useFeed()
  let queue: Promise<void> = Promise.resolve()

  function isPending(projectId: number, id: string): boolean {
    return pending.value.includes(keyOf(projectId, id))
  }

  function failureOf(projectId: number, id: string): string | undefined {
    return failures.value[keyOf(projectId, id)]
  }

  async function run(projectId: number, document: ArtifactDocument, allowOpen: boolean, instructions?: string): Promise<void> {
    try {
      await triageArtifact(projectId, document.id, instructions, allowOpen)
      feed.notify(t('artifacts.triage.done', { title: document.title }))
    } catch (error) {
      const reason = String(error)
      failures.value = { ...failures.value, [keyOf(projectId, document.id)]: reason }
      feed.notify(t('artifacts.triage.failed', { title: document.title, reason }))
    } finally {
      pending.value = pending.value.filter((key) => key !== keyOf(projectId, document.id))
    }
  }

  async function answerConsent(accepted: boolean, remember = false): Promise<void> {
    const asked = consent.value
    consent.value = null
    // Sem conseguir lembrar, a escolha ainda vale para esta triagem.
    if (accepted && remember) await saveSetting(ARTIFACT_TRIAGE_OPEN_SETTING_KEY, 'true').catch((error) => feed.notify(String(error)))
    asked?.answer(accepted)
  }

  // Provedor que não garante um turno sem ferramentas só lê conteúdo de terceiros se a pessoa aceitar o risco.
  async function mayRunOpen(): Promise<{ proceed: boolean; allowOpen: boolean }> {
    // Uma falha aqui se repete na própria triagem, que mostra o motivo no artefato.
    const access = await fetchArtifactTriageAccess().catch(() => null)
    if (!access || access.isolated || access.allowed || !access.provider) return { proceed: true, allowOpen: false }
    const { provider } = access
    const accepted = await new Promise<boolean>((answer) => (consent.value = { provider, answer }))
    return { proceed: accepted, allowOpen: accepted }
  }

  // Um turno por vez: soltar vários links não abre vários agentes em paralelo.
  async function enqueue(projectId: number, documents: readonly ArtifactDocument[], instructions?: string): Promise<void> {
    if (documents.length === 0 || consent.value) return
    const { proceed, allowOpen } = await mayRunOpen()
    if (!proceed) return
    for (const document of documents.filter(({ id }) => !isPending(projectId, id))) {
      const key = keyOf(projectId, document.id)
      pending.value = [...pending.value, key]
      delete failures.value[key]
      queue = queue.then(() => run(projectId, document, allowOpen, instructions))
    }
  }

  return { isPending, failureOf, consent, answerConsent, enqueue }
})

export function hasTriageContent(document: ArtifactDocument): boolean {
  return document.body.trim() !== '' || (Boolean(document.filePath) && isReadableFile(document.filePath))
}
