// Fecho da jornada: o app não pode terminar com trabalho pendurado, e as respostas do usuário ficam como evidência.
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { STORE } from '../store-acessor.mjs'

const ANSWERS_FILE = 'respostas-do-usuario.json'
const COVERED_FILE = 'botoes-cobertos.json'

async function checkClosing({ check, screen, user, readDb, evaluate, projectId, outDir }) {
  writeFileSync(join(outDir, ANSWERS_FILE), JSON.stringify(user.answered, null, 2))
  writeFileSync(join(outDir, COVERED_FILE), JSON.stringify(screen.covered, null, 2))
  await user.waitIdle('fim da jornada')
  const pending = await user.pendingCards()
  check('nenhum cartão ficou esperando o usuário', pending.length === 0, pending)
  const runs = readDb('SELECT id, agent, state FROM orch_runs WHERE ended_at IS NULL')
  check('nenhum turno ficou aberto com o time ocioso', runs.length === 0, runs)
  const executions = readDb(`SELECT item_id, outcome FROM task_executions WHERE project_id = ${projectId} AND ended_at IS NULL`)
  check('nenhuma execução de card ficou aberta', executions.length === 0, executions)
  const errors = await evaluate(`${STORE('feed')}.feed.filter((entry) => entry.type === 'error').map((entry) => entry.message ?? entry.text)`)
  check('o app não mostrou nenhum erro na conversa', errors.length === 0, errors)
}

export const CLOSING_SCENARIOS = [['encerramento', checkClosing]]
