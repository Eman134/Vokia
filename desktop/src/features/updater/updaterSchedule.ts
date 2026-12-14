export const UPDATE_INTERVAL_HOURS = [1, 4, 12, 24, 0] as const
export type UpdateIntervalHours = (typeof UPDATE_INTERVAL_HOURS)[number]

export const DEFAULT_UPDATE_INTERVAL_HOURS: UpdateIntervalHours = 4

export function normalizeUpdateIntervalHours(raw: unknown): UpdateIntervalHours {
  if (raw === null || raw === undefined || raw === '') {
    return DEFAULT_UPDATE_INTERVAL_HOURS
  }
  const num = typeof raw === 'number' ? raw : Number(raw)
  if (Number.isFinite(num) && (UPDATE_INTERVAL_HOURS as readonly number[]).includes(num)) {
    return num as UpdateIntervalHours
  }
  return DEFAULT_UPDATE_INTERVAL_HOURS
}

export function shouldRunAutoCheck(params: {
  now: number
  lastCheckedAt: number | null
  intervalHours: UpdateIntervalHours
  isVisible: boolean
}): boolean {
  if (params.intervalHours === 0 || !params.isVisible) {
    return false
  }
  if (params.lastCheckedAt === null) {
    return true
  }
  const intervalMs = params.intervalHours * 60 * 60 * 1000
  return params.now - params.lastCheckedAt >= intervalMs
}

export function isVersionDismissed(params: {
  version: string
  dismissedVersion: string | null
  silent: boolean
}): boolean {
  if (!params.silent || !params.dismissedVersion) {
    return false
  }
  return params.version === params.dismissedVersion
}
