const STORAGE_KEY = 'vokia.providers.dismissedUpdates'

// Versão que o usuário dispensou em cada provedor: o aviso só volta quando sai outra.
export type DismissedUpdates = Record<string, string | null>

export function readDismissedUpdates(): DismissedUpdates {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') as DismissedUpdates
  } catch {
    return {}
  }
}

export function writeDismissedUpdates(updates: DismissedUpdates): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(updates))
  } catch {
    // Sem armazenamento, a dispensa vale só até fechar o app.
  }
}
