const KNOWN_PROVIDER_LABELS: Readonly<Record<string, string>> = {
  claude: 'Claude',
  codex: 'Codex',
  gemini: 'Gemini',
  opencode: 'OpenCode',
  antigravity: 'Antigravity',
}

export function knownProviderLabel(providerId: string): string | undefined {
  return KNOWN_PROVIDER_LABELS[providerId.trim().toLowerCase()]
}
