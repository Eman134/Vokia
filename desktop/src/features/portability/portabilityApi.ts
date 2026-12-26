import { invoke } from '@tauri-apps/api/core'

export type PortabilityKind = 'role' | 'agent' | 'flow' | 'all'
export type ImportConflictStrategy = 'reuse' | 'clone' | 'overwrite'

export interface FlowCatalogItem {
  id: string
  name: string
  leaderAgent: string | null
  agentCount: number
}

export interface AgentCatalogItem {
  id: string
  name: string
  role: string
  roleId: string | null
  avatar: string
}

export interface RoleCatalogItem {
  id: string
  name: string
  description: string
}

export interface ProjectCatalogSummary {
  projectId: number
  projectName: string
  projectColor: string | null
  projectSymbol: string
  flows: FlowCatalogItem[]
  agents: AgentCatalogItem[]
  roles: RoleCatalogItem[]
}

export interface ImportPreview {
  kind: 'role' | 'agent' | 'flow' | string
  schema: string
  flows: string[]
  agents: string[]
  roles: string[]
  conflicts: string[]
}

export interface ImportResult {
  kind: string
  importedFlows: string[]
  importedAgents: string[]
  importedRoles: string[]
}

export function listProjectsCatalogSummary(): Promise<ProjectCatalogSummary[]> {
  return invoke('list_projects_catalog_summary')
}

export function exportRoleBundle(projectId: number, roleId: string): Promise<string> {
  return invoke('export_role_bundle', { projectId, roleId })
}

export function exportAgentBundle(projectId: number, agentId: string): Promise<string> {
  return invoke('export_agent_bundle', { projectId, agentId })
}

export function exportFlowBundle(projectId: number, flowId: string): Promise<string> {
  return invoke('export_flow_bundle', { projectId, flowId })
}

export function previewImportBundle(targetProjectId: number, json: string): Promise<ImportPreview> {
  return invoke('preview_import_bundle', { targetProjectId, json })
}

export function applyImportBundle(
  targetProjectId: number,
  json: string,
  strategy: ImportConflictStrategy,
): Promise<ImportResult> {
  return invoke('apply_import_bundle', { targetProjectId, json, strategy })
}

export function cloneFromProject(
  sourceProjectId: number,
  targetProjectId: number,
  kind: PortabilityKind,
  ids: string[],
): Promise<ImportResult> {
  return invoke('clone_from_project', { sourceProjectId, targetProjectId, kind, ids })
}

export function downloadBundleJson(json: string, fileName: string): void {
  const url = URL.createObjectURL(new Blob([json], { type: 'application/json' }))
  const link = document.createElement('a')
  link.href = url
  link.download = fileName
  link.click()
  URL.revokeObjectURL(url)
}
