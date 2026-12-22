export interface CleanupOption {
  hours: number | null
  labelKey: string
  short: string
}

export const DEFAULT_CLEANUP_HOURS = 24

export const CLEANUP_OPTIONS: readonly CleanupOption[] = [
  { hours: null, labelKey: 'workHub.cleanup.permanent', short: '' },
  { hours: 1, labelKey: 'workHub.cleanup.h1', short: '1h' },
  { hours: 6, labelKey: 'workHub.cleanup.h6', short: '6h' },
  { hours: DEFAULT_CLEANUP_HOURS, labelKey: 'workHub.cleanup.h24', short: '24h' },
  { hours: 72, labelKey: 'workHub.cleanup.d3', short: '3d' },
  { hours: 168, labelKey: 'workHub.cleanup.d7', short: '7d' },
]

export function isCleanupSelected(room: { isTemporary: boolean; autoCleanupHours: number | null }, hours: number | null): boolean {
  if (!room.isTemporary) return hours === null
  return (room.autoCleanupHours ?? DEFAULT_CLEANUP_HOURS) === hours
}
