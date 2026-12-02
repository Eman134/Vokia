import { i18n, t } from '../../i18n'
import type { AvatarExpression } from './avatarProfiles'

export const NEW_PROFILE_LABEL = t('identities.picker.newProfile')
export const PROFILE_NAME_LABEL = t('identities.picker.profileName')
export const PROFILE_SHAPE_LABEL = t('identities.picker.profileShape')
export const PROFILE_COLOR_LABEL = t('identities.picker.profileColor')
export const PROFILE_EXPRESSION_LABEL = t('identities.picker.profileExpression')
export const SAVE_PROFILE_LABEL = t('identities.picker.saveProfile')
export const CANCEL_PROFILE_LABEL = t('common.cancel')
export const PROFILE_PREVIEW_LABEL = t('identities.picker.profilePreview')
export const PROFILE_PREVIEW_EMOTIONS_LABEL = t('identities.picker.profilePreviewEmotions')

export const EXPRESSION_LABELS: Record<AvatarExpression, string> = {
  get feliz() { return t('identities.expressions.feliz') },
  get curioso() { return t('identities.expressions.curioso') },
  get focado() { return t('identities.expressions.focado') },
  get sonolento() { return t('identities.expressions.sonolento') },
  get pensando() { return t('identities.expressions.pensando') },
  get atento() { return t('identities.expressions.atento') },
  get preocupado() { return t('identities.expressions.preocupado') },
  get comemorando() { return t('identities.expressions.comemorando') },
}

export const PROFILE_NAME_INVALID = t('identities.picker.nameInvalid')
export const PROFILE_NAME_IN_USE = t('identities.picker.nameInUse')
export const PROFILE_COMBINATION_INVALID = t('identities.picker.combinationInvalid')
export const PROFILE_LOAD_BAD_FORMAT = t('identities.picker.loadBadFormat')

export function profileSaveFailed(reason: string): string {
  return t('identities.picker.saveFailed', { reason })
}

export function profileLoadUnreadable(reason: string): string {
  return t('identities.picker.loadUnreadable', { reason })
}

export function profilesDiscarded(count: number): string {
  return i18n.global.t('identities.picker.profilesDiscarded', { count }, count)
}
