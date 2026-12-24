// Fecho da jornada: o app não pode terminar com trabalho pendurado, e as respostas do usuário ficam como evidência.
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { STORE } from '../store-acessor.mjs'

const ANSWERS_FILE = 'respostas-do-usuario.json'
const COVERED_FILE = 'botoes-cobertos.json'

async function checkClosing({ check, screen, user, readDb, evaluate, projectId, outDir, model }) {
  writeFileSync(join(outDir, ANSWERS_FILE), JSON.stringify(user.answered, null, 2))
  writeFileSync(join(outDir, COVERED_FILE), JSON.stringify(screen.covered, null, 2))
  await user.waitIdle('fim da jornada')
  const pending = await user.pendingCards()
  check('nenhum cartão ficou esperando o usuário', pending.length === 0, pending)
  const runs = readDb('SELECT id, agent, state FROM orch_runs WHERE ended_at IS NULL')
  check('nenhum turno ficou aberto com o time ocioso', runs.length === 0, runs)
  // Em revisão a execução segue aberta de propósito: quem a encerra é o usuário, ao concluir o card.
  // A thread de um protótipo também fica em andamento enquanto o usuário não a conclui.
  const executions = readDb(`SELECT run.item_id, run.outcome, card."column" FROM task_executions run LEFT JOIN backlog_items card ON card.project_id = run.project_id AND card.id = run.item_id WHERE run.project_id = ${projectId} AND run.ended_at IS NULL AND COALESCE(card."column", '') <> 'In review' AND COALESCE(card.description, '') NOT LIKE '%](artifact://%'`)
  check('nenhuma execução ficou aberta fora da revisão', executions.length === 0, executions)
  const models = readDb(`SELECT DISTINCT json_extract(usage, '$.model') AS model FROM messages WHERE project_id = ${projectId} AND usage IS NOT NULL`)
  check('todo turno usou o modelo que o usuário escolheu', models.length > 0 && models.every((used) => used.model?.includes(model)), models)
  const errors = await evaluate(`${STORE('feed')}.feed.filter((entry) => entry.type === 'error').map((entry) => entry.message ?? entry.text)`)
  check('o app não mostrou nenhum erro na conversa', errors.length === 0, errors)
}

export const CLOSING_SCENARIOS = [['encerramento', checkClosing]]
