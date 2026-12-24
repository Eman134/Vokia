import { computed, ref } from 'vue'
import { matchesTokens, tokenize } from '../search/palette/queryMatching'
import { SETTINGS_NAV_GROUPS, SETTINGS_SECTIONS, settingsSectionLabel, type SettingsNavGroup } from './configuracoesSample'

export interface SettingsNavEntry {
  id: string
  label: string
  // Opções da seção que casam com a busca: dizem por que ela apareceu.
  matches: readonly string[]
}

function entryFor(id: string, tokens: readonly string[]): SettingsNavEntry | null {
  const label = settingsSectionLabel(id)
  if (tokens.length === 0) return { id, label, matches: [] }
  const section = SETTINGS_SECTIONS.find((one) => one.title === id)
  const items = (section?.items ?? []).flatMap((item) =>
    'label' in item && item.kind !== 'group' ? [{ label: item.label, text: `${item.label} ${item.hint ?? ''}` }] : [],
  )
  const matches = items.filter((item) => matchesTokens(item.text, tokens)).map((item) => item.label)
  const ownText = `${label} ${section?.description ?? ''} ${(section?.keywords ?? []).join(' ')}`
  return matches.length > 0 || matchesTokens(ownText, tokens) ? { id, label, matches } : null
}

export function useSettingsNav() {
  const query = ref('')
  const tokens = computed(() => tokenize(query.value))
  const groups = computed(() =>
    SETTINGS_NAV_GROUPS.map((group: SettingsNavGroup) => ({
      label: group.label,
      entries: group.sections.flatMap((id) => entryFor(id, tokens.value) ?? []),
    })).filter((group) => group.entries.length > 0),
  )
  const firstMatch = computed(() => (tokens.value.length > 0 ? (groups.value[0]?.entries[0]?.id ?? null) : null))
  return { query, groups, firstMatch }
}
