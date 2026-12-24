import { createI18n } from 'vue-i18n'
import { APP_LANGUAGE_SETTING_KEY, fetchSettings } from '../features/settings/settingsApi'
import ptBR from './locales/pt-BR.json'
import enUS from './locales/en-US.json'

export type AppLanguage = 'auto' | 'pt-BR' | 'en-US'
export type ResolvedLocale = 'pt-BR' | 'en-US'

export const LANGUAGE_OPTIONS: { value: AppLanguage; labelKey?: string; label: string }[] = [
  { value: 'auto', labelKey: 'settings.languageAuto', label: 'Seguir idioma do sistema (Automático)' },
  { value: 'pt-BR', label: 'Português (Brasil)' },
  { value: 'en-US', label: 'English (US)' },
]

export function normalizeAppLanguage(raw: string | undefined): AppLanguage {
  if (raw === 'pt-BR' || raw === 'en-US' || raw === 'auto') return raw
  if (raw === 'en' || raw?.toLowerCase().startsWith('en-')) return 'en-US'
  return 'auto'
}

export function resolveLocale(lang: AppLanguage): ResolvedLocale {
  if (lang === 'pt-BR' || lang === 'en-US') return lang
  const nav = typeof navigator !== 'undefined' ? navigator.language : 'pt-BR'
  if (nav.toLowerCase().startsWith('en')) return 'en-US'
  return 'pt-BR'
}

export const i18n = createI18n({
  legacy: false,
  locale: resolveLocale('auto'),
  fallbackLocale: 'pt-BR',
  messages: {
    'pt-BR': ptBR,
    'en-US': enUS,
  },
})

export function currentLocale(): ResolvedLocale {
  return i18n.global.locale.value as ResolvedLocale
}

/** Nome de um idioma pelo código, escrito no idioma da interface: idioma novo não pede tradução nova. */
export function languageName(code: string): string {
  const locale = currentLocale()
  const name = new Intl.DisplayNames([locale], { type: 'language' }).of(code) ?? code
  return name.charAt(0).toLocaleUpperCase(locale) + name.slice(1)
}

export function t(key: string, params?: Record<string, unknown>): string {
  return params ? i18n.global.t(key, params) : i18n.global.t(key)
}

export function applyAppLanguage(lang: AppLanguage): ResolvedLocale {
  const resolved = resolveLocale(lang)
  i18n.global.locale.value = resolved
  if (typeof document !== 'undefined') {
    document.documentElement.lang = resolved
  }
  return resolved
}

export async function loadAppLanguage(): Promise<AppLanguage> {
  try {
    const settings = await fetchSettings()
    const lang = normalizeAppLanguage(settings[APP_LANGUAGE_SETTING_KEY])
    applyAppLanguage(lang)
    return lang
  } catch {
    applyAppLanguage('auto')
    return 'auto'
  }
}
