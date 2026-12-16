import { computed, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { isUnassigned } from '../../backlog/backlogTypes'
import { useBacklog } from '../../backlog/useBacklog'
import { useRunItem } from '../../backlog/useRunItem'
import { useTriage } from '../../backlog/useTriage'
import { useNavigation } from '../../../shell/useNavigation'
import { useFeed } from '../useFeed'

type TaskCommand = 'triar' | 'iniciar'

const TASK_COMMAND = /^\/(triar|iniciar)(?:\s+(.*))?$/i
// Cada comando só oferece os cards da coluna em que ele faz sentido.
const COLUMN_BY_COMMAND: Record<TaskCommand, string> = { triar: 'Backlog', iniciar: 'Ready' }

// "/triar" e "/iniciar" escolhem um card na lista em vez de mandar texto para o agente.
export function useTaskCommand(draft: Ref<string>) {
  const { t } = useI18n()
  const backlog = useBacklog()
  const triage = useTriage()
  const runItem = useRunItem()
  const feed = useFeed()
  const navigation = useNavigation()

  const match = computed(() => {
    const found = TASK_COMMAND.exec(draft.value.trimStart())
    if (!found) return null
    const command = found[1]!.toLowerCase() as TaskCommand
    const query = (found[2] ?? '').trim().toLowerCase()
    const items = backlog.items.filter(
      (item) =>
        item.column === COLUMN_BY_COMMAND[command] &&
        (query === '' || item.title.toLowerCase().includes(query) || item.id.toLowerCase().includes(query)),
    )
    return { command, items }
  })

  async function triageItem(itemId: string): Promise<boolean> {
    const item = backlog.items.find((candidate) => candidate.id === itemId)
    if (!item || !isUnassigned(item)) return false
    await triage.requestTriage(item)
    feed.notify(t('team.composer.triageStarted', { id: item.id, title: item.title }))
    navigation.openTriage(item.id)
    return true
  }

  async function runCard(itemId: string): Promise<boolean> {
    const item = backlog.items.find((candidate) => candidate.id === itemId)
    if (!item || !runItem.canRun(item.id)) return false
    await runItem.run(item.id)
    feed.notify(t('team.composer.runStarted', { id: item.id, title: item.title }))
    return true
  }

  // Quando o comando não se aplica ao card, abre o card para o usuário decidir.
  async function select(itemId: string): Promise<void> {
    const command = match.value?.command
    draft.value = ''
    if (!backlog.items.some((item) => item.id === itemId)) return
    const handled = command === 'triar' ? await triageItem(itemId) : command === 'iniciar' ? await runCard(itemId) : false
    if (!handled) backlog.open(itemId)
  }

  return { match, select }
}
