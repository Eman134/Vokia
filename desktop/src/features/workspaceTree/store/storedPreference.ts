// Preferências do painel guardadas no localStorage; sem acesso a ele (ex.: modo restrito) valem os padrões.
export function readStoredBoolean(key: string): boolean {
  try {
    return localStorage.getItem(key) === 'true'
  } catch {
    return false
  }
}

export function readStoredNumber(key: string, fallback: number, min: number, max: number): number {
  try {
    const raw = Number(localStorage.getItem(key))
    if (Number.isFinite(raw) && raw >= min && raw <= max) return raw
  } catch {
    // Sem acesso ao localStorage.
  }
  return fallback
}

export function writeStored(key: string, value: string): void {
  try {
    localStorage.setItem(key, value)
  } catch {
    // Ignora erro de armazenamento.
  }
}
