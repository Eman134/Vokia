import { t } from '../../i18n'
import type { BacklogColumn } from './backlogTypes'

export const ALL_FEATURES_VALUE = 'todas'

export const TASKS_COPY = {
  get newRequestDialogTitle() { return t('backlog.newRequestDialogTitle') },
  get newRequestTitleLabel() { return t('backlog.newRequestTitleLabel') },
  get newRequestDescriptionLabel() { return t('backlog.newRequestDescriptionLabel') },
  get newRequestTitlePlaceholder() { return t('backlog.newRequestTitlePlaceholder') },
  get newRequestDescriptionPlaceholder() { return t('backlog.newRequestDescriptionPlaceholder') },
  get newRequestCancel() { return t('common.cancel') },
  get newRequestSubmit() { return t('backlog.createRequest') },
  get newRequestCreating() { return t('backlog.creatingRequest') },
  get noProjectNotice() { return t('backlog.noProjectNotice') },
}

export interface ColumnMeta {
  name: BacklogColumn
  colorToken: string
}

export const COLUMN_META: readonly ColumnMeta[] = [
  { name: 'Backlog', colorToken: 'faint' },
  { name: 'Ready', colorToken: 'accent' },
  { name: 'In progress', colorToken: 'accent' },
  { name: 'In review', colorToken: 'warn' },
  { name: 'Done', colorToken: 'ok' },
]
