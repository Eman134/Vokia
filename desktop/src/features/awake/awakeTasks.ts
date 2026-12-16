import { SHELL_PROVIDER_ID, type PtySessionInfo } from '../terminal/ptyApi'

export type PtySessionStatus = Pick<PtySessionInfo, 'alive' | 'providerId'>

/**
 * Returns true when a PTY terminal session is currently running an agent
 * (i.e. alive and not a plain system shell).
 */
export function isRunningAgentPtySession(session: PtySessionStatus): boolean {
  if (!session.alive) return false
  const provider = session.providerId.trim()
  return provider !== '' && provider !== SHELL_PROVIDER_ID
}

/**
 * Determines whether "Tasks only" keep-awake should assert, considering both
 * active team/feed agents and running agent terminals on the Terminals page.
 */
export function hasActiveAwakeTasks(params: {
  pendingAgentCount: number
  ptySessions: readonly PtySessionStatus[]
}): boolean {
  if (params.pendingAgentCount > 0) return true
  return params.ptySessions.some(isRunningAgentPtySession)
}
