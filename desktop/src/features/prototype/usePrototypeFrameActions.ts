import { ref, type ComputedRef, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import { pickFolder } from '../projects/projectsApi'
import { useProjects } from '../projects/useProjects'
import {
  commentOnPrototype,
  deletePrototypeFrame,
  exportPrototype,
  putPrototypeAsset,
  putPrototypeFrame,
} from './prototypeApi'
import { defaultHtmlTemplate, type PrototypeDevice, type PrototypeDocument, type PrototypeFrame } from './prototypeTypes'

const ASSET_MAX_BYTES = 1536 * 1024
const ASSET_NAME_UNSAFE = /[^A-Za-z0-9._-]+/g
const ASSET_TYPES = /^(image\/(png|jpeg|gif|webp|svg\+xml)|font\/(woff2?))$/

interface FrameActionsContext {
  document: Ref<ArtifactDocument>
  proto: ComputedRef<PrototypeDocument>
  onUpdated: (doc: ArtifactDocument) => void
  showStatus: (text: string, error?: boolean) => void
  showError: (error: unknown) => void
}

function newFrameId(): string {
  return `frame-${Date.now().toString(36)}`
}

function readDataUri(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(file)
  })
}

// Toda escrita do canvas passa por aqui: valida projeto, chama o backend e devolve o artefato ou o erro no status.
export function usePrototypeFrameActions(ctx: FrameActionsContext) {
  const { t } = useI18n()
  const projects = useProjects()
  const savingCode = ref(false)

  async function run<T>(task: (projectId: number, id: string) => Promise<T>): Promise<T | null> {
    const projectId = projects.selected?.id
    if (!projectId) return null
    try {
      return await task(projectId, ctx.document.value.id)
    } catch (error) {
      ctx.showError(error)
      return null
    }
  }

  const frameOf = (frameId: string | null | undefined): PrototypeFrame | undefined =>
    ctx.proto.value.frames.find((frame) => frame.id === frameId)

  async function writeFrame(frame: Parameters<typeof putPrototypeFrame>[2]): Promise<void> {
    const updated = await run((projectId, id) => putPrototypeFrame(projectId, id, frame))
    if (updated) ctx.onUpdated(updated)
  }

  function resizeFrame(payload: { frameId: string; device: PrototypeDevice; width: number; height: number }): Promise<void> {
    const frame = frameOf(payload.frameId)
    if (!frame) return Promise.resolve()
    return writeFrame({ frameId: frame.id, title: frame.title, width: payload.width, height: payload.height, device: payload.device })
  }

  function moveFrame(frameId: string, position: { x: number; y: number }): Promise<void> {
    const frame = frameOf(frameId)
    if (!frame) return Promise.resolve()
    return writeFrame({ frameId: frame.id, title: frame.title, x: position.x, y: position.y })
  }

  async function arrangeFrames(positions: Map<string, { x: number; y: number }>): Promise<number> {
    let moved = 0
    for (const frame of ctx.proto.value.frames) {
      const next = positions.get(frame.id)
      if (!next || (frame.x === next.x && frame.y === next.y)) continue
      await writeFrame({ frameId: frame.id, title: frame.title, x: next.x, y: next.y })
      moved += 1
    }
    return moved
  }

  function duplicateFrame(frameId: string): Promise<void> {
    const frame = frameOf(frameId)
    if (!frame) return Promise.resolve()
    const title = t('prototype.copyOf', { title: frame.title })
    return writeFrame({ frameId: newFrameId(), title, width: frame.width, height: frame.height, device: frame.device, html: frame.html ?? defaultHtmlTemplate(title) })
  }

  async function removeFrame(frameId: string): Promise<void> {
    if (ctx.proto.value.frames.length <= 1) return
    const updated = await run((projectId, id) => deletePrototypeFrame(projectId, id, frameId))
    if (updated) ctx.onUpdated(updated)
  }

  async function saveCode(frameId: string, draft: { title: string; html: string }): Promise<void> {
    const frame = frameOf(frameId)
    if (!frame || savingCode.value) return
    savingCode.value = true
    try {
      await writeFrame({ frameId: frame.id, title: draft.title, width: frame.width, height: frame.height, device: frame.device, html: draft.html })
    } finally {
      savingCode.value = false
    }
  }

  async function copyFrameHtml(frameId?: string | null): Promise<void> {
    const frame = frameOf(frameId) ?? ctx.proto.value.frames[0]
    if (!frame?.html) return
    try {
      await navigator.clipboard.writeText(frame.html)
      ctx.showStatus(t('prototype.copiedHtml', { title: frame.title }))
    } catch {
      ctx.showStatus(t('prototype.copyFailed'), true)
    }
  }

  // A pasta escolhida recebe uma subpasta com o id do protótipo, para não espalhar index.html entre outros arquivos.
  async function exportHtml(): Promise<void> {
    const picked = await pickFolder().catch((error: unknown) => {
      ctx.showError(error)
      return null
    })
    if (!picked) return
    const separator = picked.includes('\\') ? '\\' : '/'
    const result = await run((projectId, id) => exportPrototype(projectId, id, `${picked.replace(/[\\/]+$/, '')}${separator}${id}`))
    if (result) ctx.showStatus(t('prototype.exported', { dir: result.dir, count: result.files.length }))
  }

  async function uploadAsset(file: File): Promise<void> {
    if (!ASSET_TYPES.test(file.type) || file.size > ASSET_MAX_BYTES) {
      ctx.showStatus(t('prototype.assetRejected', { name: file.name }), true)
      return
    }
    const name = file.name.replace(ASSET_NAME_UNSAFE, '-')
    const dataUri = await readDataUri(file)
    if (await run((projectId, id) => putPrototypeAsset(projectId, id, name, dataUri))) ctx.showStatus(t('prototype.assetAdded', { ref: `asset:${name}` }))
  }

  async function removeAsset(name: string): Promise<void> {
    await run((projectId, id) => putPrototypeAsset(projectId, id, name, null))
  }

  async function changeComment(change: Parameters<typeof commentOnPrototype>[2]): Promise<void> {
    await run((projectId, id) => commentOnPrototype(projectId, id, change))
  }

  return {
    savingCode,
    resizeFrame,
    moveFrame,
    arrangeFrames,
    duplicateFrame,
    removeFrame,
    saveCode,
    copyFrameHtml,
    exportHtml,
    uploadAsset,
    removeAsset,
    changeComment,
  }
}
