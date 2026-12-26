import { ref } from 'vue'
import { createArtifact, deleteArtifact, persistArtifactFile } from '../artifacts/artifactApi'
import { useFeed } from '../team/useFeed'
import type { Attachment } from './attachmentBlock'

const FILE_ARTIFACT_KIND = 'arquivo'
const USER_AUTHOR = 'user'
const ATTACHMENT_PROJECT_RE = /[\\/]attachments[\\/](\d+)[\\/]/

// Fora do composable: a mesma imagem aparece em mais de uma tela e não deve oferecer salvar de novo.
const savedPaths = ref<ReadonlySet<string>>(new Set())

/** Projeto dono do anexo, lido da pasta em que o Vokia o guardou. */
export function attachmentProjectId(path: string): number | null {
  const match = ATTACHMENT_PROJECT_RE.exec(path)
  return match ? Number(match[1]) : null
}

/** Copia o anexo temporário para a pasta permanente de Artefatos do projeto dele. */
export function useSaveAttachmentArtifact() {
  const feed = useFeed()
  const savingPath = ref<string | null>(null)

  async function save(attachment: Attachment): Promise<void> {
    const projectId = attachmentProjectId(attachment.path)
    if (projectId === null || savingPath.value !== null || savedPaths.value.has(attachment.path)) return
    savingPath.value = attachment.path
    try {
      const document = await createArtifact(projectId, {
        kind: FILE_ARTIFACT_KIND,
        title: attachment.name,
        filePath: attachment.path,
        author: USER_AUTHOR,
      })
      try {
        await persistArtifactFile(projectId, document.id)
      } catch (error) {
        await deleteArtifact(projectId, document.id)
        throw error
      }
      savedPaths.value = new Set([...savedPaths.value, attachment.path])
    } catch (error) {
      feed.notify(error instanceof Error ? error.message : String(error))
    } finally {
      savingPath.value = null
    }
  }

  return { savedPaths, savingPath, save }
}
