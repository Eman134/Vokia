import { useI18n } from 'vue-i18n'
import { useBalloons } from '../balloon/useBalloons'

// O retorno das ações do canvas usa o balão padrão do app, acima da ActionBar; erros ficam até serem dispensados.
export function useCanvasStatus() {
  const { t } = useI18n()
  const balloons = useBalloons()
  let errorCount = 0

  function showStatus(text: string, error = false): void {
    if (!error) {
      balloons.alert(text)
      return
    }
    errorCount += 1
    balloons.enqueue({
      id: `prototype-error:${errorCount}`,
      kind: 'error',
      source: 'conversa',
      title: text,
      actions: [{ id: 'dismiss', label: t('balloon.dismiss'), primary: true }],
    })
  }

  function showError(error: unknown): void {
    showStatus(error instanceof Error ? error.message : String(error), true)
  }

  return { showStatus, showError }
}
