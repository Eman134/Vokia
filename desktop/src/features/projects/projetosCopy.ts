import { i18n } from '../../i18n'

const t = (key: string) => i18n.global.t(key)

export const PROJECTS_COPY = {
  get title() { return t('projects.title') },
  get newProject() { return t('projects.newProject') },
  get open() { return t('projects.open') },
  get edit() { return t('common.edit') },
  get save() { return t('common.save') },
  get emptyPath() { return t('projects.emptyPath') },
  get previewHeading() { return t('projects.wizard.previewHeading') },
  get teamNextHeading() { return t('projects.wizard.teamNextHeading') },
  get createsHeading() { return t('projects.wizard.createsHeading') },
  get createsNote() { return t('projects.wizard.createsNote') },
  get linkedRepo() { return t('projects.wizard.linkedRepo') },
  get cliNote() { return t('projects.wizard.cliNote') },
  get teamFooterHint() { return t('projects.wizard.teamFooterHint') },
  get continueToRequest() { return t('projects.wizard.continueToRequest') },
  get mapPreviewHeading() { return t('projects.wizard.mapPreviewHeading') },
  get mapPreviewNote() { return t('projects.wizard.mapPreviewNote') },
  get sharedHeading() { return t('projects.wizard.sharedHeading') },
  get sharedNote() { return t('projects.wizard.sharedNote') },
  get back() { return t('common.back') },
  get cancel() { return t('common.cancel') },
  get choose() { return t('projects.wizard.choose') },
  get pickFolder() { return t('projects.wizard.pickFolder') },
  get createWithoutRequest() { return t('projects.wizard.createWithoutRequest') },
  get summaryHeading() { return t('projects.wizard.summaryHeading') },
}

export function getStepTitles(): readonly string[] {
  return [t('projects.steps.newProject'), t('projects.steps.buildTeam'), t('projects.steps.gettingStarted')]
}

export function getCreatesItems(): readonly { name: string; text: string }[] {
  return [
    { name: '.vokia/', text: t('projects.wizard.createsVokia') },
    { name: 'worktrees/', text: t('projects.wizard.createsWorktrees') },
  ]
}

export const SAMPLE_TEAM_PREVIEW = ['Ember', 'Davi', 'Nina'] as const
