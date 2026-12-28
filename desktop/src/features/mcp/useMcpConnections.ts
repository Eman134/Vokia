import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { defineStore } from 'pinia'
import { onScopeDispose, ref } from 'vue'
import {
  fetchMcpCatalog,
  fetchMcpConnections,
  removeMcpConnection,
  saveMcpConnection,
  setMcpProjectEnabled,
  type McpCatalogEntry,
  type McpConnection,
  type McpConnectionsView,
  type McpProjectState,
} from './mcpApi'

export const useMcpConnections = defineStore('mcp-connections', () => {
  const catalog = ref<McpCatalogEntry[]>([])
  const view = ref<McpConnectionsView>({ servers: [], projects: {} })
  const loaded = ref(false)
  const error = ref<string | null>(null)

  async function load(): Promise<void> {
    error.value = null
    try {
      const [entries, connections] = await Promise.all([fetchMcpCatalog(), fetchMcpConnections()])
      catalog.value = entries
      view.value = connections
      loaded.value = true
    } catch (err) {
      error.value = String(err)
    }
  }

  async function save(connection: McpConnection, secrets: Record<string, string>, consent: boolean): Promise<void> {
    view.value = await saveMcpConnection(connection, secrets, consent)
  }

  async function remove(id: string): Promise<void> {
    view.value = await removeMcpConnection(id)
  }

  async function setProjectState(projectId: number, id: string, state: McpProjectState | null): Promise<void> {
    view.value = await setMcpProjectEnabled(projectId, id, state)
  }

  let disposed = false
  let unlisten: UnlistenFn | null = null

  void listen('mcp-connections-changed', () => {
    void load()
  })
    .then((stop) => {
      if (disposed) stop()
      else unlisten = stop
    })
    .catch(() => {})

  onScopeDispose(() => {
    disposed = true
    unlisten?.()
    unlisten = null
  })

  return { catalog, view, loaded, error, load, save, remove, setProjectState }
})
