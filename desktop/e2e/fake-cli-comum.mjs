// Lado do roteiro no CLI falso (e2e/fake-claude): a configuração entra por arquivo e as chamadas de agente saem do log do shim.
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const INTERPRETER_PREFIX = 'Você extrai a definição de uma tarefa'

export function fakeCli(dir) {
  const logPath = join(dir, 'fake-log.jsonl')
  const configPath = join(dir, 'fake-config.json')
  return {
    reset: (config = {}) => {
      rmSync(logPath, { force: true })
      writeFileSync(configPath, JSON.stringify(config))
    },
    // Só as chamadas de agente (o interpretador não conta), na ordem em que o CLI as recebeu.
    agentCalls: () =>
      existsSync(logPath)
        ? readFileSync(logPath, 'utf8')
            .split('\n')
            .filter(Boolean)
            .map((line) => JSON.parse(line))
            .filter((entry) => !entry.role.startsWith(INTERPRETER_PREFIX))
        : [],
  }
}
