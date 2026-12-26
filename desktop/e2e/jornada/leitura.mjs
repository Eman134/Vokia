// Conferência do resultado: só leitura do que o app gravou. Nada aqui cria, muda ou apaga; quem age é o usuário pela tela.
export function createReader({ invoke, projectId, folder }) {
  async function query(command, args = {}) {
    const result = await invoke(command, { projectId, ...args })
    if (result.err !== undefined) throw new Error(`${command} falhou: ${JSON.stringify(result.err)}`)
    return result.ok
  }

  const board = () => query('list_backlog')
  const card = async (id) => (await board()).items.find((item) => item.id === id) ?? null
  const stages = async (id) => (await board()).items.filter((item) => item.parent === id)
  const plan = async (id) => (await board()).plans.find((entry) => entry.itemId === id) ?? null
  const artifacts = () => query('list_artifacts')
  const artifact = (id) => query('get_artifact', { id })
  const taskCard = (itemId) => query('get_task_card', { itemId })
  const channels = () => query('list_channels')
  const memories = () => query('list_project_memories', { args: { projectId } })
  const pauses = () => query('list_agent_pauses')

  const screens = async (id) => JSON.parse((await artifact(id)).body).frames

  // Um card pode rodar na pasta do projeto ou num worktree só dele, conforme a escolha do usuário e do mapa.
  const deliveryFolder = async (id) => (await card(id)).worktreePath ?? folder

  return { artifact, artifacts, board, card, channels, deliveryFolder, memories, pauses, plan, screens, stages, taskCard }
}
