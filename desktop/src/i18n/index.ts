import { createI18n } from 'vue-i18n'

export type AppLanguage = 'auto' | 'pt-BR' | 'en' | 'es'

export const LANGUAGE_OPTIONS: { value: AppLanguage; label: string }[] = [
  { value: 'auto', label: 'Seguir idioma do usuário (Automático)' },
  { value: 'pt-BR', label: 'Português (Brasil)' },
  { value: 'en', label: 'English' },
  { value: 'es', label: 'Español' },
]

export function resolveLocale(lang: AppLanguage): 'pt-BR' | 'en' | 'es' {
  if (lang !== 'auto') return lang
  const nav = typeof navigator !== 'undefined' ? navigator.language : 'pt-BR'
  if (nav.startsWith('en')) return 'en'
  if (nav.startsWith('es')) return 'es'
  return 'pt-BR'
}

export const i18n = createI18n({
  legacy: false,
  locale: 'pt-BR',
  fallbackLocale: 'pt-BR',
  messages: {
    'pt-BR': {},
    en: {},
    es: {},
  },
})
