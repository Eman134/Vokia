import { useBalloons } from '../balloon/useBalloons'
import { useErrorBalloon } from '../balloon/useErrorBalloon'

// O retorno das ações do canvas usa o balão padrão do app, acima da ActionBar; erros ficam até serem dispensados.
export function useCanvasStatus() {
  const balloons = useBalloons()
  const { reportError } = useErrorBalloon()

  function showStatus(text: string, error = false): void {
    if (error) reportError(text)
    else balloons.alert(text)
  }

  return { showStatus, showError: reportError }
}
