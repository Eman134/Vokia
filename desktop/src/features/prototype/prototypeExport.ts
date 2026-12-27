import type { ArtifactDocument } from '../artifacts/artifactApi'
import { exportPrototypeZip, pickPrototypeZipTarget, type PrototypeZipResult } from './prototypeApi'

const FILE_NAME_UNSAFE = /[\\/:*?"<>|]+/g

// null quando a pessoa cancela o diálogo.
export async function savePrototypeZip(projectId: number, { id, title }: Pick<ArtifactDocument, 'id' | 'title'>): Promise<PrototypeZipResult | null> {
  const name = title.replace(FILE_NAME_UNSAFE, '-').trim() || id
  const path = await pickPrototypeZipTarget(`${name}.zip`)
  return path ? exportPrototypeZip(projectId, id, path) : null
}
