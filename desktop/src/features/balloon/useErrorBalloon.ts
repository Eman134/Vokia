import { t } from '../../i18n'
import { errorSummary } from '../team/errorSummary'
import { useBalloons } from './useBalloons'

let reported = 0

// Falha de uma ação local (salvar, copiar, excluir): sai no balão padrão acima da ActionBar, nunca como aviso solto na tela.
export function useErrorBalloon() {
  const balloons = useBalloons()

  function reportError(error: unknown): void {
    const message = error instanceof Error ? error.message : String(error)
    const { title, detail } = errorSummary(message)
    reported += 1
    balloons.enqueue({
      id: `local-error:${reported}`,
      kind: 'error',
      source: 'conversa',
      title,
      details: detail === '' ? undefined : detail,
      actions: [{ id: 'dismiss', label: t('balloon.dismiss'), primary: true }],
    })
  }

  return { reportError }
}
