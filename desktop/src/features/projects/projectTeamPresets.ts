import packageJson from '../../../package.json' with { type: 'json' }
import { i18n } from '../../i18n'
import { applyImportBundle } from '../portability/portabilityApi'
import type { ModelTier } from '../team/teamApi'

type LayerKind = 'planejar' | 'implementar' | 'revisar'

// Valores aceitos pelo banco: o fluxo com qualquer outro é recusado na importação.
const FLOW_START = '__inicio'
const FLOW_END = '__fim'
const START_EVENT = 'plano_aprovado'
const DONE_EVENT = 'tarefa_concluida'

export type ProjectPlaybook = 'general' | 'dev' | 'design' | 'research' | 'ops' | 'content'

export interface PresetRoleDef {
  slug: string
  name: string
  description: string
  instructions: string
}

export interface PresetAgentDef {
  slug: string
  name: string
  role: string
  roleSlug: string
  avatar: string
  modelTier: ModelTier
  extraInstructions: string
  layerSlug: string
  posX: number
  posY: number
}

export interface ProjectTeamPreset {
  id: ProjectPlaybook
  autoScanGraph: boolean
  flowName: string
  flowInstructions: string
  roles: PresetRoleDef[]
  agents: PresetAgentDef[]
  layers: { slug: string; name: string; kind: LayerKind; position: number; description: string }[]
}

interface RawPresetSpec {
  id: ProjectPlaybook
  autoScanGraph: boolean
  roles: readonly string[]
  layers: readonly { slug: string; kind: LayerKind; position: number }[]
  agents: readonly {
    slug: string
    name: string
    roleSlug: string
    avatar: string
    modelTier: ModelTier
    layerSlug: string
    posX: number
    posY: number
  }[]
}

const RAW_PRESETS: readonly RawPresetSpec[] = [
  {
    id: 'dev',
    autoScanGraph: true,
    roles: ['tech-lead', 'backend-dev', 'frontend-dev', 'qa-engineer'],
    layers: [
      { slug: 'plan', kind: 'planejar', position: 0 },
      { slug: 'build', kind: 'implementar', position: 1 },
      { slug: 'review', kind: 'revisar', position: 2 },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', roleSlug: 'tech-lead', avatar: 'argo', modelTier: 'advanced', layerSlug: 'plan', posX: 120, posY: 160 },
      { slug: 'flint', name: 'Flint', roleSlug: 'backend-dev', avatar: 'flint', modelTier: 'intermediate', layerSlug: 'build', posX: 360, posY: 80 },
      { slug: 'lumen', name: 'Lumen', roleSlug: 'frontend-dev', avatar: 'lumen', modelTier: 'intermediate', layerSlug: 'build', posX: 360, posY: 240 },
      { slug: 'vigil', name: 'Vigil', roleSlug: 'qa-engineer', avatar: 'vigil', modelTier: 'intermediate', layerSlug: 'review', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'design',
    autoScanGraph: false,
    roles: ['ux-researcher', 'ui-designer', 'ux-writer', 'visual-qa'],
    layers: [
      { slug: 'discovery', kind: 'planejar', position: 0 },
      { slug: 'craft', kind: 'implementar', position: 1 },
      { slug: 'polish', kind: 'revisar', position: 2 },
    ],
    agents: [
      { slug: 'scout', name: 'Scout', roleSlug: 'ux-researcher', avatar: 'scout', modelTier: 'intermediate', layerSlug: 'discovery', posX: 120, posY: 160 },
      { slug: 'lumen', name: 'Lumen', roleSlug: 'ui-designer', avatar: 'lumen', modelTier: 'advanced', layerSlug: 'craft', posX: 360, posY: 80 },
      { slug: 'quill', name: 'Quill', roleSlug: 'ux-writer', avatar: 'quill', modelTier: 'basic', layerSlug: 'craft', posX: 360, posY: 240 },
      { slug: 'vigil', name: 'Vigil', roleSlug: 'visual-qa', avatar: 'vigil', modelTier: 'intermediate', layerSlug: 'polish', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'research',
    autoScanGraph: true,
    roles: ['lead-researcher', 'analyst', 'reviewer'],
    layers: [
      { slug: 'scope', kind: 'planejar', position: 0 },
      { slug: 'analyze', kind: 'implementar', position: 1 },
      { slug: 'verify', kind: 'revisar', position: 2 },
    ],
    agents: [
      { slug: 'scout', name: 'Scout', roleSlug: 'lead-researcher', avatar: 'scout', modelTier: 'intermediate', layerSlug: 'scope', posX: 120, posY: 160 },
      { slug: 'argo', name: 'Argo', roleSlug: 'analyst', avatar: 'argo', modelTier: 'advanced', layerSlug: 'analyze', posX: 360, posY: 160 },
      { slug: 'vigil', name: 'Vigil', roleSlug: 'reviewer', avatar: 'vigil', modelTier: 'intermediate', layerSlug: 'verify', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'ops',
    autoScanGraph: false,
    roles: ['sre-lead', 'infra-eng', 'auditor'],
    layers: [
      { slug: 'plan', kind: 'planejar', position: 0 },
      { slug: 'execute', kind: 'implementar', position: 1 },
      { slug: 'audit', kind: 'revisar', position: 2 },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', roleSlug: 'sre-lead', avatar: 'argo', modelTier: 'advanced', layerSlug: 'plan', posX: 120, posY: 160 },
      { slug: 'flint', name: 'Flint', roleSlug: 'infra-eng', avatar: 'flint', modelTier: 'intermediate', layerSlug: 'execute', posX: 360, posY: 160 },
      { slug: 'vigil', name: 'Vigil', roleSlug: 'auditor', avatar: 'vigil', modelTier: 'advanced', layerSlug: 'audit', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'content',
    autoScanGraph: false,
    roles: ['strategist', 'copywriter', 'editor'],
    layers: [
      { slug: 'brief', kind: 'planejar', position: 0 },
      { slug: 'draft', kind: 'implementar', position: 1 },
      { slug: 'edit', kind: 'revisar', position: 2 },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', roleSlug: 'strategist', avatar: 'argo', modelTier: 'advanced', layerSlug: 'brief', posX: 120, posY: 160 },
      { slug: 'quill', name: 'Quill', roleSlug: 'copywriter', avatar: 'quill', modelTier: 'intermediate', layerSlug: 'draft', posX: 360, posY: 160 },
      { slug: 'scout', name: 'Scout', roleSlug: 'editor', avatar: 'scout', modelTier: 'basic', layerSlug: 'edit', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'general',
    autoScanGraph: false,
    roles: ['coordinator', 'specialist', 'reviewer'],
    layers: [
      { slug: 'plan', kind: 'planejar', position: 0 },
      { slug: 'exec', kind: 'implementar', position: 1 },
      { slug: 'review', kind: 'revisar', position: 2 },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', roleSlug: 'coordinator', avatar: 'argo', modelTier: 'advanced', layerSlug: 'plan', posX: 120, posY: 160 },
      { slug: 'flint', name: 'Flint', roleSlug: 'specialist', avatar: 'flint', modelTier: 'intermediate', layerSlug: 'exec', posX: 360, posY: 160 },
      { slug: 'vigil', name: 'Vigil', roleSlug: 'reviewer', avatar: 'vigil', modelTier: 'intermediate', layerSlug: 'review', posX: 600, posY: 160 },
    ],
  },
]

function presetText(key: string): string {
  return i18n.global.t(key)
}

function buildLocalizedPreset(spec: RawPresetSpec): ProjectTeamPreset {
  const base = `projects.teamPresets.${spec.id}`
  return {
    id: spec.id,
    autoScanGraph: spec.autoScanGraph,
    get flowName() {
      return presetText(`${base}.flowName`)
    },
    get flowInstructions() {
      return presetText(`${base}.flowInstructions`)
    },
    roles: spec.roles.map((slug) => ({
      slug,
      get name() {
        return presetText(`${base}.roles.${slug}.name`)
      },
      get description() {
        return presetText(`${base}.roles.${slug}.description`)
      },
      get instructions() {
        return presetText(`${base}.roles.${slug}.instructions`)
      },
    })),
    layers: spec.layers.map((layer) => ({
      slug: layer.slug,
      kind: layer.kind,
      position: layer.position,
      get name() {
        return presetText(`${base}.layers.${layer.slug}.name`)
      },
      get description() {
        return presetText(`${base}.layers.${layer.slug}.description`)
      },
    })),
    agents: spec.agents.map((agent) => ({
      slug: agent.slug,
      name: agent.name,
      roleSlug: agent.roleSlug,
      avatar: agent.avatar,
      modelTier: agent.modelTier,
      layerSlug: agent.layerSlug,
      posX: agent.posX,
      posY: agent.posY,
      get role() {
        return presetText(`${base}.roles.${agent.roleSlug}.name`)
      },
      get extraInstructions() {
        return presetText(`${base}.agents.${agent.slug}`)
      },
    })),
  }
}

export const PROJECT_TEAM_PRESETS: readonly ProjectTeamPreset[] = RAW_PRESETS.map(buildLocalizedPreset)

export function presetById(id: ProjectPlaybook): ProjectTeamPreset {
  return PROJECT_TEAM_PRESETS.find((preset) => preset.id === id) ?? PROJECT_TEAM_PRESETS[0]
}

const CENTER_X = 800
const START_Y = 60
const FIRST_ROW_Y = 175
const ROW_STEP_Y = 135
const GATEWAY_STEP_Y = 115
const COL_STEP_X = 224

export function buildTeamPresetBundleJson(playbook: ProjectPlaybook): string {
  const preset = presetById(playbook)

  const gateways: Array<{ key: string; kind: 'paralelo'; posX: number; posY: number }> = []
  const edges: Array<Record<string, unknown>> = []
  const positions = new Map<string, { x: number; y: number }>()
  let position = 0

  const byLayer = (slug: string) => preset.agents.filter((a) => a.layerSlug === slug)
  const connect = (fromNode: string, toNode: string, whenEvent: string, kind: LayerKind) => {
    edges.push({
      fromNode,
      toNode,
      link: 'fluxo',
      syncMode: 'sincrona',
      whenEvent,
      isDefault: true,
      action: toNode === FLOW_END ? 'escalar' : 'delegar',
      kind,
      curve: 0,
      instructions: '',
      position: position++,
    })
  }

  // Agrupa agentes por camada na ordem do fluxo; se a primeira camada tiver mais de um agente,
  // o primeiro fica isolado como líder para o início ter saída única até o líder.
  const stages: Array<{ agents: PresetAgentDef[]; kind: LayerKind }> = []
  for (const layer of preset.layers) {
    const members = byLayer(layer.slug)
    if (members.length === 0) continue
    if (stages.length === 0 && members.length > 1) {
      stages.push({ agents: [members[0]], kind: layer.kind })
      stages.push({ agents: members.slice(1), kind: layer.kind })
    } else {
      stages.push({ agents: members, kind: layer.kind })
    }
  }

  const leaderSlug = stages[0]?.agents[0]?.slug ?? null
  let y = FIRST_ROW_Y
  let previousAnchor = FLOW_START
  let previousKind: LayerKind = 'planejar'

  stages.forEach((stage, stageIndex) => {
    const event = stageIndex === 0 ? START_EVENT : DONE_EVENT
    if (stage.agents.length === 1) {
      const agent = stage.agents[0]
      positions.set(agent.slug, { x: CENTER_X, y })
      connect(previousAnchor, agent.slug, event, stage.kind)
      previousAnchor = agent.slug
      previousKind = stage.kind
      y += ROW_STEP_Y
    } else {
      const splitKey = `gw-split-${stageIndex}`
      const joinKey = `gw-join-${stageIndex}`
      gateways.push({ key: splitKey, kind: 'paralelo', posX: CENTER_X, posY: y })
      connect(previousAnchor, splitKey, event, stage.kind)
      y += GATEWAY_STEP_Y

      const startX = CENTER_X - ((stage.agents.length - 1) * COL_STEP_X) / 2
      stage.agents.forEach((agent, colIndex) => {
        positions.set(agent.slug, { x: startX + colIndex * COL_STEP_X, y })
        connect(splitKey, agent.slug, DONE_EVENT, stage.kind)
        connect(agent.slug, joinKey, DONE_EVENT, stage.kind)
      })
      y += GATEWAY_STEP_Y

      gateways.push({ key: joinKey, kind: 'paralelo', posX: CENTER_X, posY: y })
      previousAnchor = joinKey
      previousKind = stage.kind
      y += GATEWAY_STEP_Y
    }
  })

  if (stages.length > 0) {
    connect(previousAnchor, FLOW_END, DONE_EVENT, previousKind)
  }

  const bundle = {
    schema: 'vokia/flow@1',
    exportedAt: new Date().toISOString(),
    appVersion: packageJson.version,
    payload: {
      slug: `preset-${preset.id}`,
      name: preset.flowName,
      leaderAgentSlug: leaderSlug,
      instructions: preset.flowInstructions,
      finalValidation: 'manual',
      startX: CENTER_X,
      startY: START_Y,
      endX: CENTER_X,
      endY: y,
      judgeFullFlow: false,
      layers: preset.layers.map((layer) => ({
        slug: layer.slug,
        name: layer.name,
        description: layer.description,
        position: layer.position,
        kind: layer.kind,
        instructions: '',
      })),
      roles: preset.roles.map((role) => ({
        slug: role.slug,
        name: role.name,
        description: role.description,
        instructions: role.instructions,
      })),
      agents: preset.agents.map((agent) => ({
        slug: agent.slug,
        name: agent.name,
        role: agent.role,
        roleSlug: agent.roleSlug,
        avatar: agent.avatar,
        cli: '',
        model: '',
        modelTier: agent.modelTier,
        followDefaultLlm: true,
        fallback: [],
        extraInstructions: agent.extraInstructions,
        extraDirs: [],
      })),
      placements: preset.agents.map((agent) => {
        const point = positions.get(agent.slug) ?? { x: agent.posX, y: agent.posY }
        return {
          agentSlug: agent.slug,
          layerSlug: agent.layerSlug,
          instructions: '',
          maxInstances: 1,
          posX: point.x,
          posY: point.y,
          criteria: '',
        }
      }),
      gateways,
      edges,
    },
  }

  return JSON.stringify(bundle)
}

export async function applyTeamPresetToProject(
  projectId: number,
  playbook: ProjectPlaybook,
  strategy: 'reuse' | 'overwrite' | 'clone' = 'reuse',
): Promise<void> {
  await applyImportBundle(projectId, buildTeamPresetBundleJson(playbook), strategy)
}
