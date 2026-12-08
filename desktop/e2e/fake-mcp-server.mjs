// Servidor MCP mínimo por stdio para o E2E de conexões: responde initialize e tools/list com duas ferramentas.
import { createInterface } from 'node:readline'

const TOOLS = [{ name: 'eco', description: 'Devolve o texto', inputSchema: { type: 'object' } }, { name: 'soma', description: 'Soma dois números', inputSchema: { type: 'object' } }]
const send = (message) => process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`)

createInterface({ input: process.stdin }).on('line', (line) => {
  const request = JSON.parse(line)
  if (request.method === 'initialize') {
    send({ id: request.id, result: { protocolVersion: '2025-03-26', capabilities: { tools: {} }, serverInfo: { name: 'fake-mcp', version: '1' } } })
  } else if (request.method === 'tools/list') {
    send({ id: request.id, result: { tools: TOOLS } })
  }
})
