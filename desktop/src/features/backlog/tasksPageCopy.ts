import { i18n } from '../../i18n'
import type { BacklogColumn } from './backlogTypes'

const t = (key: string) => i18n.global.t(key)

export const TASKS_TITLE = t('backlog.title')
export function sprintsButtonLabel() { return t('backlog.sprintsButton') }
export const SPRINTS_BUTTON_LABEL = t('backlog.sprintsButton')
export function sprintAllLabel() { return t('backlog.sprintAll') }
export const SPRINT_ALL_LABEL = t('backlog.sprintAll')
export function sprintNoneLabel() { return t('backlog.sprintNone') }
export const SPRINT_NONE_LABEL = t('backlog.sprintNone')
export function newRequestLabel() { return t('backlog.newRequest') }
export const NEW_REQUEST_LABEL = t('backlog.newRequest')
export const NEW_REQUEST_DIALOG_TITLE = t('backlog.newRequestDialogTitle')
export const NEW_REQUEST_TITLE_LABEL = t('backlog.newRequestTitleLabel')
export const NEW_REQUEST_DESCRIPTION_LABEL = t('backlog.newRequestDescriptionLabel')
export const NEW_REQUEST_TITLE_PLACEHOLDER = t('backlog.newRequestTitlePlaceholder')
export const NEW_REQUEST_DESCRIPTION_PLACEHOLDER = t('backlog.newRequestDescriptionPlaceholder')
export const NEW_REQUEST_CANCEL_LABEL = t('common.cancel')
export const NEW_REQUEST_SUBMIT_LABEL = t('backlog.createRequest')
export const NEW_REQUEST_CREATING_LABEL = t('backlog.creatingRequest')
export const NEW_REQUEST_NO_PROJECT_NOTICE = t('backlog.noProjectNotice')
export const EMPTY_COLUMN_TEXT = t('backlog.emptyColumn')

export const ALL_FEATURES_VALUE = 'todas'
export const ALL_FEATURES_LABEL = t('backlog.allFeatures')
export const LOADING_TEXT = t('backlog.loading')
export const EMPTY_BOARD_TITLE = t('backlog.emptyBoardTitle')
export const EMPTY_BOARD_TEXT = t('backlog.emptyBoardText')
export const LOAD_ERROR_PREFIX = t('backlog.loadErrorPrefix')

export const DONE_GROUP_TODAY_LABEL = 'Hoje'
export const DONE_GROUP_WEEK_LABEL = 'Esta semana'
export const DONE_GROUP_OLDER_LABEL = 'Anteriores'
export const DONE_SHOW_ALL_LABEL = 'Ver todos'
export const DONE_SHOW_LESS_LABEL = 'Mostrar menos'
export const DONE_COLLAPSE_LABEL = 'Recolher'
export const DONE_EXPAND_LABEL = 'Expandir'

export const TASKS_COPY = {
  get title() { return t('backlog.title') },
  get sprintsButton() { return t('backlog.sprintsButton') },
  get sprintAll() { return t('backlog.sprintAll') },
  get sprintNone() { return t('backlog.sprintNone') },
  get newRequest() { return t('backlog.newRequest') },
  get newRequestDialogTitle() { return t('backlog.newRequestDialogTitle') },
  get newRequestTitleLabel() { return t('backlog.newRequestTitleLabel') },
  get newRequestDescriptionLabel() { return t('backlog.newRequestDescriptionLabel') },
  get newRequestTitlePlaceholder() { return t('backlog.newRequestTitlePlaceholder') },
  get newRequestDescriptionPlaceholder() { return t('backlog.newRequestDescriptionPlaceholder') },
  get newRequestCancel() { return t('common.cancel') },
  get newRequestSubmit() { return t('backlog.createRequest') },
  get newRequestCreating() { return t('backlog.creatingRequest') },
  get noProjectNotice() { return t('backlog.noProjectNotice') },
  get emptyColumn() { return t('backlog.emptyColumn') },
  get allFeatures() { return t('backlog.allFeatures') },
  get loading() { return t('backlog.loading') },
  get emptyBoardTitle() { return t('backlog.emptyBoardTitle') },
  get emptyBoardText() { return t('backlog.emptyBoardText') },
  get loadErrorPrefix() { return t('backlog.loadErrorPrefix') },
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
