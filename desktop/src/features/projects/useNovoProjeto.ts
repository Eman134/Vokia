import { nextTick, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useNavigation } from '../../shell/useNavigation'
import { useRoles } from '../agents/useRoles'
import { useGraphScan } from '../memory/useGraphScan'
import { useGuidedTour } from '../onboarding/useGuidedTour'
import { useOrchestration } from '../orchestration/useOrchestration'
import { DEFAULT_EXECUTION_MODE, type ExecutionMode } from '../permissions/executionModes'
import { useExecutionMode } from '../permissions/useExecutionMode'
import type { Agent } from '../team/events'
import { useRequests } from '../team/useRequests'
import { useRoster } from '../team/useRoster'
import { DEFAULT_PROJECT_COLOR } from './projectColors'
import { DEFAULT_PROJECT_ICON } from './projectIcons'
import {
  createProject,
  inspectFolder,
  inspectGithubRepo,
  isProjectError,
  pickFolder,
  updateProject,
  type CloneMode,
  type NewProjectInput,
  type OriginKind,
  type ProjectErrorCode,
} from './projectsApi'
import {
  applyImportBundle,
  cloneFromProject,
} from '../portability/portabilityApi'
import {
  applyTeamPresetToProject,
  presetById,
  type ProjectPlaybook,
} from './projectTeamPresets'
import { useProjects } from './useProjects'

export type WizardStep = 1 | 2 | 3
export type { ProjectPlaybook }
export type TeamSetupMode = 'preset' | 'copy' | 'import'
export type ErrorField = 'path' | 'repo' | 'parentDir' | 'branch' | 'symbol' | 'general'

export interface WizardError {
  field: ErrorField
  message: string
}

const FIRST_STEP: WizardStep = 1
const LAST_STEP: WizardStep = 3

const ERROR_FIELD: Record<ProjectErrorCode, ErrorField> = {
  GitNotInstalled: 'path',
  FolderNotFound: 'path',
  NotADirectory: 'path',
  GhNotInstalled: 'repo',
  GhNotAuthenticated: 'repo',
  InvalidRepoRef: 'repo',
  RepoNotFound: 'repo',
  GhFailed: 'repo',
  DestinationExists: 'parentDir',
  BranchNotFound: 'branch',
  CloneFailed: 'general',
  CloneTimeout: 'general',
  ProjectAlreadyAdded: 'general',
  CreateInProgress: 'general',
  InvalidIcon: 'symbol',
  InvalidColor: 'general',
  ProjectNotFound: 'general',
  ProjectBusy: 'general',
  ProjectHasNoFolder: 'general',
  Db: 'general',
}

export const useNovoProjeto = defineStore('newProject', () => {
  const navigation = useNavigation()
  const guidedTour = useGuidedTour()
  const projects = useProjects()
  const executionModes = useExecutionMode()
  const orchestration = useOrchestration()
  const roster = useRoster()
  const roles = useRoles()

  const step = ref<WizardStep>(FIRST_STEP)
  const originKind = ref<OriginKind>('folder')
  const path = ref('')
  const repo = ref('')
  const mode = ref<CloneMode>('link')
  const parentDir = ref('')
  const branch = ref('')
  const linkedRepo = ref<string | null>(null)
  const name = ref('')
  const symbol = ref<string>(DEFAULT_PROJECT_ICON)
  const color = ref<string>(DEFAULT_PROJECT_COLOR)
  const description = ref('')
  const executionMode = ref<ExecutionMode>(DEFAULT_EXECUTION_MODE)
  const playbook = ref<ProjectPlaybook>('general')
  const teamSetupMode = ref<TeamSetupMode>('preset')
  const copySourceProjectId = ref<number | null>(null)
  const importBundleJson = ref('')
  const setupCommand = ref('')
  const verificationCommands = ref('')
  const autoScanGraph = ref(true)

  function selectPlaybook(nextPlaybook: ProjectPlaybook): void {
    playbook.value = nextPlaybook
    autoScanGraph.value = presetById(nextPlaybook).autoScanGraph
  }
  const firstRequest = ref('')
  const firstRequestAgent = ref<Agent | null>(null)
  const nameEdited = ref(false)
  const busy = ref(false)
  const error = ref<WizardError | null>(null)
  const graphScan = useGraphScan()
  const requests = useRequests()

  watch([path, repo, parentDir, branch], () => {
    error.value = null
  })

  watch(path, () => {
    linkedRepo.value = null
  })

  function messageOf(cause: unknown): string {
    return isProjectError(cause) ? cause.message : String(cause)
  }

  async function choosePath() {
    const picked = await pickFolder()
    if (picked !== null) path.value = picked
  }

  async function chooseParent() {
    const picked = await pickFolder()
    if (picked !== null) parentDir.value = picked
  }

  function applyDefaults(detectedName: string) {
    if (!nameEdited.value) name.value = detectedName
  }

  async function inspect() {
    if (busy.value) return
    busy.value = true
    error.value = null
    try {
      if (originKind.value === 'folder') {
        const info = await inspectFolder(path.value.trim())
        path.value = info.path
        await nextTick()
        linkedRepo.value = info.githubRepo
        applyDefaults(info.name)
      } else {
        linkedRepo.value = null
        if (parentDir.value.trim() === '') {
          error.value = { field: 'parentDir', message: t('projects.wizard.parentRequired') }
          return
        }
        const info = await inspectGithubRepo(repo.value.trim())
        applyDefaults(info.name)
      }
      step.value = 2
    } catch (cause) {
      const field = isProjectError(cause) ? (ERROR_FIELD[cause.code] ?? 'general') : 'general'
      error.value = { field, message: messageOf(cause) }
    } finally {
      busy.value = false
    }
  }

  function setName(value: string) {
    name.value = value
    nameEdited.value = true
  }

  function setSymbol(value: string) {
    symbol.value = value
  }

  function next() {
    if (step.value < LAST_STEP) step.value = (step.value + 1) as WizardStep
  }

  function reset() {
    step.value = FIRST_STEP
    originKind.value = 'folder'
    path.value = ''
    repo.value = ''
    mode.value = 'link'
    parentDir.value = ''
    branch.value = ''
    linkedRepo.value = null
    name.value = ''
    symbol.value = DEFAULT_PROJECT_ICON
    color.value = DEFAULT_PROJECT_COLOR
    description.value = ''
    executionMode.value = DEFAULT_EXECUTION_MODE
    playbook.value = 'general'
    teamSetupMode.value = 'preset'
    copySourceProjectId.value = null
    importBundleJson.value = ''
    setupCommand.value = ''
    verificationCommands.value = ''
    autoScanGraph.value = true
    firstRequest.value = ''
    firstRequestAgent.value = null
    nameEdited.value = false
    busy.value = false
    error.value = null
  }

  function back() {
    if (step.value === FIRST_STEP) {
      reset()
      navigation.openHome()
      if (projects.projects.length > 0) navigation.goTo('projetos')
      return
    }
    step.value = (step.value - 1) as WizardStep
  }

  function goBackTo(target: WizardStep) {
    if (target < step.value) step.value = target
  }

  function buildInput(): NewProjectInput {
    const base = { name: name.value, symbol: symbol.value, description: description.value, color: color.value }
    if (originKind.value === 'folder') {
      return { ...base, origin: { kind: 'folder', path: path.value } }
    }
    return {
      ...base,
      origin: {
        kind: 'github',
        repo: repo.value.trim(),
        mode: mode.value,
        parentDir: parentDir.value,
        branch: branch.value.trim() || null,
      },
    }
  }

  async function create(sendInitial = false) {
    if (busy.value) return
    busy.value = true
    error.value = null
    try {
      const wasEmpty = projects.projects.length === 0
      const hadOneProject = projects.projects.length === 1
      const initialPrompt = sendInitial ? firstRequest.value.trim() : ''
      const initialAgent = firstRequestAgent.value
      const scanAfter = autoScanGraph.value
      const chosenMode = executionMode.value
      const chosenSetup = setupCommand.value.trim()
      const chosenVerification = verificationCommands.value.trim()
      const created = await createProject(buildInput())
      if (chosenSetup || chosenVerification) {
        await updateProject(created.id, {
          name: created.name,
          symbol: created.symbol,
          description: created.description,
          color: created.color ?? color.value,
          setupCommand: chosenSetup,
          verificationCommands: chosenVerification,
        })
      }
      await executionModes.setProjectDefault(created.id, chosenMode)
      if (teamSetupMode.value === 'copy' && copySourceProjectId.value !== null) {
        await cloneFromProject(copySourceProjectId.value, created.id, 'all', [])
      } else if (teamSetupMode.value === 'import' && importBundleJson.value.trim() !== '') {
        await applyImportBundle(created.id, importBundleJson.value, 'clone')
      } else {
        await applyTeamPresetToProject(created.id, playbook.value, 'overwrite')
      }
      await projects.select(created.id)
      await Promise.all([orchestration.load(), roster.load(), roles.load()])
      reset()
      if (scanAfter) {
        void graphScan.startScan(created)
      }
      await navigation.enterProject(created)
      // Só depois de entrar no projeto: antes, a navegação da criação tiraria o usuário da etapa aberta pelo tour.
      if (wasEmpty) {
        guidedTour.onFirstProjectCreated()
      } else if (hadOneProject) {
        guidedTour.onSecondProjectCreated()
      }
      if (initialPrompt !== '') {
        await requests.send(initialPrompt, initialAgent, { projectId: created.id, userAuthored: true })
      }
    } catch (cause) {
      error.value = { field: 'general', message: messageOf(cause) }
    } finally {
      busy.value = false
    }
  }

  return {
    step, originKind, path, repo, mode, parentDir, branch, linkedRepo, name, symbol, color, description,
    executionMode, playbook, teamSetupMode, copySourceProjectId, importBundleJson, setupCommand, verificationCommands, autoScanGraph, firstRequest, firstRequestAgent, busy, error,
    choosePath, chooseParent, inspect, setName, setSymbol, selectPlaybook, next, back, goBackTo, create, reset,
  }
})
