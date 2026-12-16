import { i18n } from '../../../i18n'
import type { SettingsActionId, SettingsControl, SettingsItem, SettingsPanelEditor, SettingsSectionData } from './settingsCatalogTypes'

const t = (key: string) => i18n.global.t(key)

// Cada texto é um getter: o catálogo é montado uma vez e o idioma troca ao vivo.
export function row(labelKey: string, control: SettingsControl, hintKey?: string): SettingsItem {
  return {
    kind: 'row',
    get label() {
      return t(labelKey)
    },
    get hint() {
      return hintKey ? t(hintKey) : undefined
    },
    control,
  }
}

export function group(labelKey: string): SettingsItem {
  return {
    kind: 'group',
    get label() {
      return t(labelKey)
    },
  }
}

export function panel(labelKey: string, hintKey: string, editor: SettingsPanelEditor): SettingsItem {
  return {
    kind: 'panel',
    get label() {
      return t(labelKey)
    },
    get hint() {
      return t(hintKey)
    },
    editor,
  }
}

export function note(textKey: string): SettingsItem {
  return {
    kind: 'note',
    get text() {
      return t(textKey)
    },
  }
}

export function actionButton(labelKey: string, id: SettingsActionId): SettingsControl {
  return {
    kind: 'actions',
    actions: [
      {
        get label() {
          return t(labelKey)
        },
        variant: 'quiet',
        id,
      },
    ],
  }
}

export function section(title: string, descriptionKey: string, items: readonly SettingsItem[], keywords?: readonly string[]): SettingsSectionData {
  return {
    title,
    get description() {
      return t(descriptionKey)
    },
    items,
    keywords,
  }
}

