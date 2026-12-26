const SECONDS_PER_MINUTE = 60

export function formatClock(totalSeconds: number): string {
  const seconds = String(totalSeconds % SECONDS_PER_MINUTE).padStart(2, '0')
  return `${Math.floor(totalSeconds / SECONDS_PER_MINUTE)}:${seconds}`
}
