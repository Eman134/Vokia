import { invoke } from '@tauri-apps/api/core'
import { invokeUpload } from '../attachments/attachmentsApi'
import type { BacklogItem } from '../backlog/backlogTypes'

const LIST_ARTIFACT_KINDS_COMMAND = 'list_artifact_kinds'
const LIST_ARTIFACTS_COMMAND = 'list_artifacts'
const GET_ARTIFACT_COMMAND = 'get_artifact'
const CREATE_ARTIFACT_COMMAND = 'create_artifact'
const UPDATE_ARTIFACT_COMMAND = 'update_artifact'
const DELETE_ARTIFACT_COMMAND = 'delete_artifact'
const ARCHIVE_ARTIFACT_COMMAND = 'archive_artifact'
const SET_ARTIFACT_CHECK_COMMAND = 'set_artifact_check'
const SET_ARTIFACT_CRITERION_COMMAND = 'set_artifact_criterion'
const UPDATE_ITEM_PLAN_COMMAND = 'update_item_plan'
const IMPORT_PLAN_COMMAND = 'import_plan'
const SAVE_PLAN_MARKDOWN_COMMAND = 'save_plan_markdown'
const PICK_IMPORT_FILE_COMMAND = 'pick_import_file'
const PICK_ARTIFACT_FILE_COMMAND = 'pick_artifact_file'
const OPEN_ARTIFACT_FILE_COMMAND = 'open_artifact_file'
const REVEAL_ARTIFACT_FILE_COMMAND = 'reveal_artifact_file'
const LIST_ARTIFACT_GROUPS_COMMAND = 'list_artifact_groups'
const CREATE_ARTIFACT_GROUP_COMMAND = 'create_artifact_group'
const UPDATE_ARTIFACT_GROUP_COMMAND = 'update_artifact_group'
const DELETE_ARTIFACT_GROUP_COMMAND = 'delete_artifact_group'
const ASSIGN_ARTIFACTS_GROUP_COMMAND = 'assign_artifacts_group'
const LIST_ARTIFACT_VERSIONS_COMMAND = 'list_artifact_versions'
const SAVE_ARTIFACT_VERSION_COMMAND = 'save_artifact_version'
const RESTORE_ARTIFACT_VERSION_COMMAND = 'restore_artifact_version'
const DUPLICATE_ARTIFACT_COMMAND = 'duplicate_artifact'
const IMPORT_ARTIFACT_FILE_COMMAND = 'import_artifact_file'
const IMPORT_ARTIFACT_LINK_COMMAND = 'import_artifact_link'
const REFRESH_ARTIFACT_LINK_COMMAND = 'refresh_artifact_link'
const TRIAGE_ARTIFACT_COMMAND = 'triage_artifact'
const GET_ARTIFACT_TRIAGE_ACCESS_COMMAND = 'get_artifact_triage_access'
const PLAN_ARTIFACT_PREFIX = 'plano-'

// O backend só devolve texto; o conflito de edição é reconhecido por este trecho da mensagem (DbError::ArtifactConflict).
const CONFLICT_MESSAGE_MARKER = 'foi alterado depois da sua leitura'
// Mesmo motivo, para DbError::PlanStageStarted: o id da etapa vem no texto.
const STAGE_STARTED_PATTERN = /A etapa (\S+) já foi iniciada/

export const PLAN_KIND = 'plano'
export const LINK_KIND = 'link'

export type ArtifactKindId = 'documento' | 'especificacao' | 'checklist' | 'arquitetura' | 'decisao' | 'arquivo' | 'prototipo' | typeof LINK_KIND

export interface ArtifactKindInfo {
  kind: ArtifactKindId
  label: string
  description: string
  template: string
}

export interface ArtifactSummary {
  id: string
  kind: ArtifactKindId | typeof PLAN_KIND
  title: string
  summary: string
  filePath?: string
  sourceUrl?: string
  tags: string[]
  author?: string
  itemId?: string | null
  originRoomId?: string | null
  groupId?: string
  updatedAt: number
  archivedAt?: number | null
}

export interface ArtifactTab {
  id: string
  title: string
  body: string
}

export interface ArtifactVersion {
  id: number
  artifactId: string
  label: string
  title: string
  summary: string
  body: string
  tabs: ArtifactTab[]
  author?: string
  createdAt: number
}

export interface ArtifactDocument {
  id: string
  kind: ArtifactKindId
  title: string
  summary: string
  body: string
  filePath?: string
  sourceUrl?: string
  extractionError?: string
  tags: string[]
  tabs?: ArtifactTab[]
  author?: string
  itemId?: string | null
  originRoomId?: string | null
  groupId?: string
  createdAt: number
  updatedAt: number
  archivedAt?: number | null
}

export interface ArtifactGroup {
  id: string
  name: string
  description: string
  color?: string
  sortOrder: number
  createdAt: number
  updatedAt: number
}

export interface NewArtifactGroupInput {
  name: string
  description?: string
  color?: string
  sortOrder?: number
}

export interface ArtifactGroupPatch {
  name?: string
  description?: string
  color?: string
  sortOrder?: number
}

export interface ArtifactCriterion {
  id: string
  text: string
  done: boolean
  blocked?: boolean
  blockedReason?: string | null
}

export interface PlanArtifactDetail {
  id: string
  itemId: string
  title: string
  summary: string
  points: string[]
  estimate: string
  risks: string[]
  tags: string[]
  detail: string
  author?: string
  criteria: ArtifactCriterion[]
  createdAt: number
  updatedAt: number
}

export interface PrototypeArchive {
  path: string
  title: string
}

// `prototype` vem preenchido quando o arquivo é um .zip exportado pelo Vokia; nesse caso `text` fica vazio.
export interface ImportFile {
  name: string
  text: string
  prototype: PrototypeArchive | null
}

export interface NewArtifactInput {
  kind: ArtifactKindId
  title: string
  summary?: string
  body?: string
  filePath?: string
  tags?: string[]
  tabs?: ArtifactTab[]
  author?: string
  groupId?: string
}

export interface ArtifactPatch {
  title?: string
  summary?: string
  body?: string
  filePath?: string
  tags?: string[]
  tabs?: ArtifactTab[]
  groupId?: string
  expectedUpdatedAt?: number
}

export function fetchArtifactKinds(): Promise<ArtifactKindInfo[]> {
  return invoke<ArtifactKindInfo[]>(LIST_ARTIFACT_KINDS_COMMAND)
}

export function fetchArtifacts(projectId: number): Promise<ArtifactSummary[]> {
  return invoke<ArtifactSummary[]>(LIST_ARTIFACTS_COMMAND, { projectId })
}

export function planArtifactId(itemId: string): string {
  return `${PLAN_ARTIFACT_PREFIX}${itemId}`
}

export function fetchArtifact(projectId: number, id: string): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>(GET_ARTIFACT_COMMAND, { projectId, id })
}

// O mesmo get_artifact devolve o plano com os critérios persistidos quando o id é plano-<card>.
export function fetchPlanArtifactById(projectId: number, id: string): Promise<PlanArtifactDetail> {
  return invoke<PlanArtifactDetail>(GET_ARTIFACT_COMMAND, { projectId, id })
}

export function fetchPlanArtifact(projectId: number, itemId: string): Promise<PlanArtifactDetail> {
  return fetchPlanArtifactById(projectId, planArtifactId(itemId))
}

export function createArtifact(projectId: number, document: NewArtifactInput): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>(CREATE_ARTIFACT_COMMAND, { projectId, document })
}

export function updateArtifact(projectId: number, id: string, patch: ArtifactPatch): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>(UPDATE_ARTIFACT_COMMAND, { projectId, id, patch })
}

export function deleteArtifact(projectId: number, id: string): Promise<void> {
  return invoke<void>(DELETE_ARTIFACT_COMMAND, { projectId, id })
}

export function archiveArtifact(projectId: number, id: string, archived: boolean): Promise<void> {
  return invoke<void>(ARCHIVE_ARTIFACT_COMMAND, { projectId, id, archived })
}

export function setArtifactCheck(projectId: number, id: string, index: number, done: boolean): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>(SET_ARTIFACT_CHECK_COMMAND, { projectId, id, index, done })
}

export function setArtifactCriterion(
  projectId: number,
  artifactId: string,
  criterionId: string,
  done: boolean,
): Promise<void> {
  return invoke<void>(SET_ARTIFACT_CRITERION_COMMAND, { projectId, artifactId, criterionId, done })
}

export function fetchArtifactGroups(projectId: number): Promise<ArtifactGroup[]> {
  return invoke<ArtifactGroup[]>(LIST_ARTIFACT_GROUPS_COMMAND, { projectId })
}

export function createArtifactGroup(projectId: number, group: NewArtifactGroupInput): Promise<ArtifactGroup> {
  return invoke<ArtifactGroup>(CREATE_ARTIFACT_GROUP_COMMAND, { projectId, group })
}

export function updateArtifactGroup(
  projectId: number,
  id: string,
  patch: ArtifactGroupPatch,
): Promise<ArtifactGroup> {
  return invoke<ArtifactGroup>(UPDATE_ARTIFACT_GROUP_COMMAND, { projectId, id, patch })
}

export function deleteArtifactGroup(projectId: number, id: string): Promise<void> {
  return invoke<void>(DELETE_ARTIFACT_GROUP_COMMAND, { projectId, id })
}

export function assignArtifactsGroup(
  projectId: number,
  artifactIds: string[],
  groupId: string | null,
): Promise<number> {
  return invoke<number>(ASSIGN_ARTIFACTS_GROUP_COMMAND, { projectId, artifactIds, groupId })
}

export function updateItemPlan(
  projectId: number,
  itemId: string,
  proposal: string,
  expectedUpdatedAt?: number,
): Promise<PlanArtifactDetail> {
  return invoke<PlanArtifactDetail>(UPDATE_ITEM_PLAN_COMMAND, { projectId, itemId, proposal, expectedUpdatedAt })
}

export function importPlan(projectId: number, title: string, proposal: string): Promise<BacklogItem> {
  return invoke<BacklogItem>(IMPORT_PLAN_COMMAND, { projectId, title, proposal })
}

// Devolve o caminho gravado, ou null quando o usuário cancela o diálogo.
export function savePlanMarkdown(suggestedName: string, content: string): Promise<string | null> {
  return invoke<string | null>(SAVE_PLAN_MARKDOWN_COMMAND, { suggestedName, content })
}

export function pickImportFile(): Promise<ImportFile | null> {
  return invoke<ImportFile | null>(PICK_IMPORT_FILE_COMMAND)
}

export function pickArtifactFile(): Promise<string | null> {
  return invoke<string | null>(PICK_ARTIFACT_FILE_COMMAND)
}

export function openArtifactFile(projectId: number, id: string): Promise<void> {
  return invoke<void>(OPEN_ARTIFACT_FILE_COMMAND, { projectId, id })
}

export function revealArtifactFile(projectId: number, id: string): Promise<void> {
  return invoke<void>(REVEAL_ARTIFACT_FILE_COMMAND, { projectId, id })
}

export function persistArtifactFile(projectId: number, id: string): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>('persist_artifact_file', { projectId, id })
}

export function fetchArtifactVersions(projectId: number, id: string): Promise<ArtifactVersion[]> {
  return invoke<ArtifactVersion[]>(LIST_ARTIFACT_VERSIONS_COMMAND, { projectId, id })
}

export function saveArtifactVersion(
  projectId: number,
  id: string,
  label?: string,
  author?: string,
): Promise<ArtifactVersion> {
  return invoke<ArtifactVersion>(SAVE_ARTIFACT_VERSION_COMMAND, { projectId, id, label, author })
}

export function restoreArtifactVersion(
  projectId: number,
  id: string,
  versionId: number,
): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>(RESTORE_ARTIFACT_VERSION_COMMAND, { projectId, id, versionId })
}

export function duplicateArtifact(projectId: number, id: string): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>(DUPLICATE_ARTIFACT_COMMAND, { projectId, id })
}

export function importArtifactFile(projectId: number, file: File): Promise<ArtifactDocument> {
  return invokeUpload<ArtifactDocument>(IMPORT_ARTIFACT_FILE_COMMAND, projectId, file.name, file)
}

export function importArtifactLink(projectId: number, url: string): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>(IMPORT_ARTIFACT_LINK_COMMAND, { projectId, url })
}

export function refreshArtifactLink(projectId: number, id: string): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>(REFRESH_ARTIFACT_LINK_COMMAND, { projectId, id })
}

export interface ArtifactTriageAccess {
  isolated: boolean
  allowed: boolean
  provider: string | null
}

export function fetchArtifactTriageAccess(): Promise<ArtifactTriageAccess> {
  return invoke<ArtifactTriageAccess>(GET_ARTIFACT_TRIAGE_ACCESS_COMMAND)
}

export function triageArtifact(projectId: number, id: string, instructions?: string, allowOpen = false): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>(TRIAGE_ARTIFACT_COMMAND, { projectId, id, instructions, allowOpen })
}

export function startedStageOf(message: string): string | undefined {
  return STAGE_STARTED_PATTERN.exec(message)?.[1]
}

export function isArtifactConflict(message: string): boolean {
  return message.includes(CONFLICT_MESSAGE_MARKER)
}
