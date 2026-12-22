// Preferências do painel guardadas no localStorage; sem acesso a ele (ex.: modo restrito) valem os padrões.
export function readStoredBoolean(key: string): boolean {
  try {
    return localStorage.getItem(key) === 'true'
  } catch {
    return false
  }
}

export function readStoredNumber<T>(key: string, fallback: T, min: number, max: number): number | T {
  try {
    const raw = Number(localStorage.getItem(key))
    if (Number.isFinite(raw) && raw >= min && raw <= max) return raw
  } catch {
    // Sem acesso ao localStorage.
  }
  return fallback
}

export function removeStored(key: string): void {
  try {
    localStorage.removeItem(key)
  } catch {
    // Ignora erro de armazenamento.
  }
}

export function writeStored(key: string, value: string): void {
  try {
    localStorage.setItem(key, value)
  } catch {
    // Ignora erro de armazenamento.
  }
}

export function readStored(key: string): string | null {
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}
