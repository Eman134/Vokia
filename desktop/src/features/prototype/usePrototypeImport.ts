import { ref } from 'vue'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import { useProjects } from '../projects/useProjects'
import { importPrototypeZip, pickPrototypeZip } from './prototypeApi'

interface PrototypeImportInput {
  onImported: (document: ArtifactDocument) => void
  onError: (message: string) => void
}

// Traz um protótipo exportado em .zip para o projeto selecionado, sempre como artefato novo.
export function usePrototypeImport({ onImported, onError }: PrototypeImportInput) {
  const projects = useProjects()
  const importing = ref(false)

  async function importZip(): Promise<void> {
    const projectId = projects.selected?.id
    if (projectId === undefined || importing.value) return
    importing.value = true
    try {
      const path = await pickPrototypeZip()
      if (!path) return
      const document = await importPrototypeZip(projectId, path)
      if (projects.selected?.id === projectId) onImported(document)
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error))
    } finally {
      importing.value = false
    }
  }

  return { importing, importZip }
}
