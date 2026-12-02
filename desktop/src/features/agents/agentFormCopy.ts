import { t } from '../../i18n'

export const DIALOG_TITLE = t('agents.form.dialogTitle')
export const EDIT_TITLE = t('agents.form.editTitle')
export const NAME_LABEL = t('agents.form.nameLabel')
export const ROLE_LABEL = t('agents.form.roleLabel')
export const NO_ROLES_HINT = t('agents.form.noRolesHint')
export const AVATAR_LABEL = t('agents.form.avatarLabel')
export const DEFAULT_PROVIDER_LABEL = t('agents.form.defaultProviderLabel')
export const CLI_LABEL = DEFAULT_PROVIDER_LABEL
export const FALLBACK_PROVIDER_LABEL = t('agents.form.fallbackProviderLabel')
export const EFFORT_LEVEL_LABEL = t('agents.form.effortLevelLabel')
export const EFFORT_LEVEL_OPTIONS = [
  { get label() { return t('providers.tierBasic') }, value: 'basic' },
  { get label() { return t('providers.tierIntermediate') }, value: 'intermediate' },
  { get label() { return t('providers.tierAdvanced') }, value: 'advanced' },
] as const
export const MODEL_LABEL = t('agents.form.modelLabel')
export const TEAM_LABEL = t('agents.form.teamLabel')
export const LAYER_LABEL = t('agents.form.layerLabel')
export const CANCEL_LABEL = t('common.cancel')
export const CREATE_LABEL = t('common.create')
export const SAVE_LABEL = t('common.save')
