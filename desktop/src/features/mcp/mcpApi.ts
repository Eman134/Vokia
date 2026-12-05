import { invoke } from '@tauri-apps/api/core'

export type McpTransport = 'http' | 'stdio'
export type McpCategory = 'code' | 'browser' | 'docs' | 'productivity' | 'data' | 'memory'
export type McpProjectState = 'on' | 'off'

export interface McpSecretSpec {
  key: string
  bearer: boolean
  required: boolean
}

export interface McpCatalogEntry {
  id: string
  name: string
  category: McpCategory
  transport: McpTransport
  url: string | null
  command: string | null
  args: string[]
  secrets: McpSecretSpec[]
  extraArg: { key: string; required: boolean } | null
  local: boolean
  oauthOnly: boolean
  docs: string
}

export interface McpConnection {
  id: string
  name: string
  catalogId: string | null
  transport: McpTransport
  url: string | null
  command: string | null
  args: string[]
  env: Record<string, string>
  secretKeys: string[]
  bearerKey: string | null
  defaultEnabled: boolean
  consentedAt: number | null
}

export interface McpConnectionView extends McpConnection {
  secretsSaved: string[]
}

export interface McpConnectionsView {
  servers: McpConnectionView[]
  projects: Record<string, Record<string, McpProjectState>>
}

export interface McpTestResult {
  toolCount: number
  tools: string[]
  elapsedMs: number
}

export interface McpImportedDraft {
  connection: McpConnection
  secrets: Record<string, string>
}

export function fetchMcpCatalog(): Promise<McpCatalogEntry[]> {
  return invoke<McpCatalogEntry[]>('list_mcp_catalog')
}

export function fetchMcpConnections(): Promise<McpConnectionsView> {
  return invoke<McpConnectionsView>('list_mcp_connections')
}

// `secrets` com valor vazio mantém o segredo já guardado; `consent` registra que a pessoa confirmou o comando ou a URL.
export function saveMcpConnection(
  connection: McpConnection,
  secrets: Record<string, string>,
  consent: boolean,
): Promise<McpConnectionsView> {
  return invoke<McpConnectionsView>('save_mcp_connection', { connection, secrets, consent })
}

export function removeMcpConnection(id: string): Promise<McpConnectionsView> {
  return invoke<McpConnectionsView>('remove_mcp_connection', { id })
}

// `state` nulo devolve o servidor ao padrão global.
export function setMcpProjectEnabled(
  projectId: number,
  id: string,
  state: McpProjectState | null,
): Promise<McpConnectionsView> {
  return invoke<McpConnectionsView>('set_mcp_project_enabled', { projectId, id, state })
}

export function testMcpConnection(connection: McpConnection, secrets: Record<string, string>): Promise<McpTestResult> {
  return invoke<McpTestResult>('test_mcp_connection', { connection, secrets })
}

export function importMcpJson(json: string): Promise<McpImportedDraft[]> {
  return invoke<McpImportedDraft[]>('import_mcp_json', { json })
}
