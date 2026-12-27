import packageJson from '../../../package.json' with { type: 'json' }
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

export const PROJECT_TEAM_PRESETS: readonly ProjectTeamPreset[] = [
  {
    id: 'dev',
    autoScanGraph: true,
    flowName: 'Engenharia',
    flowInstructions: 'Fluxo padrão de desenvolvimento: planejar, implementar (backend e frontend) e validar com QA.',
    roles: [
      { slug: 'tech-lead', name: 'Tech Lead', description: 'Arquitetura, plano técnico e divisão de tarefas.', instructions: 'Quebre demandas em etapas claras e revise a consistência técnica.' },
      { slug: 'backend-dev', name: 'Desenvolvedor Backend', description: 'APIs, banco de dados e regras de negócio.', instructions: 'Implemente mudanças de backend com testes e código limpo.' },
      { slug: 'frontend-dev', name: 'Desenvolvedor Frontend', description: 'Interface, componentes e experiência do usuário.', instructions: 'Implemente interfaces acessíveis, responsivas e alinhadas ao design system.' },
      { slug: 'qa-engineer', name: 'Engenheiro de QA', description: 'Testes, revisão e critérios de aceite.', instructions: 'Valide edge cases, regressões e confirme que todos os critérios foram atendidos.' },
    ],
    layers: [
      { slug: 'plan', name: 'Planejamento', kind: 'planejar', position: 0, description: 'Definição técnica e arquitetura.' },
      { slug: 'build', name: 'Execução', kind: 'implementar', position: 1, description: 'Implementação de código.' },
      { slug: 'review', name: 'Revisão & QA', kind: 'revisar', position: 2, description: 'Verificação final.' },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', role: 'Tech Lead', roleSlug: 'tech-lead', avatar: 'argo', modelTier: 'advanced', extraInstructions: 'Coordene a arquitetura e revise antes de concluir.', layerSlug: 'plan', posX: 120, posY: 160 },
      { slug: 'flint', name: 'Flint', role: 'Desenvolvedor Backend', roleSlug: 'backend-dev', avatar: 'flint', modelTier: 'intermediate', extraInstructions: 'Foque em confiabilidade, tipos e testes unitários.', layerSlug: 'build', posX: 360, posY: 80 },
      { slug: 'lumen', name: 'Lumen', role: 'Desenvolvedor Frontend', roleSlug: 'frontend-dev', avatar: 'lumen', modelTier: 'intermediate', extraInstructions: 'Priorize clareza visual, usabilidade e acessibilidade.', layerSlug: 'build', posX: 360, posY: 240 },
      { slug: 'vigil', name: 'Vigil', role: 'Engenheiro de QA', roleSlug: 'qa-engineer', avatar: 'vigil', modelTier: 'intermediate', extraInstructions: 'Verifique testes, typecheck e possíveis regressões.', layerSlug: 'review', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'design',
    autoScanGraph: false,
    flowName: 'Design & Produto',
    flowInstructions: 'Da pesquisa à prototipação, microcopy e revisão visual.',
    roles: [
      { slug: 'ux-researcher', name: 'UX Researcher', description: 'Fluxos de usuário, hierarquia e clareza.', instructions: 'Mapeie fricções, estados vazios e jornadas principais.' },
      { slug: 'ui-designer', name: 'UI Designer', description: 'Componentes, layout e protótipos visuais.', instructions: 'Crie telas coesas, minimalistas e fáceis de escanear.' },
      { slug: 'ux-writer', name: 'UX Writer', description: 'Copy de interface, labels e microinterações.', instructions: 'Escreva textos curtos, diretos e consistentes com o tom do produto.' },
      { slug: 'visual-qa', name: 'QA Visual', description: 'Consistência de espaçamento, contraste e responsividade.', instructions: 'Revise alinhamentos, contraste e adaptação entre tamanhos de tela.' },
    ],
    layers: [
      { slug: 'discovery', name: 'Descoberta', kind: 'planejar', position: 0, description: 'Pesquisa e arquitetura da informação.' },
      { slug: 'craft', name: 'Prototipação', kind: 'implementar', position: 1, description: 'Criação visual e copy.' },
      { slug: 'polish', name: 'Revisão Visual', kind: 'revisar', position: 2, description: 'Checklist de qualidade visual.' },
    ],
    agents: [
      { slug: 'scout', name: 'Scout', role: 'UX Researcher', roleSlug: 'ux-researcher', avatar: 'scout', modelTier: 'intermediate', extraInstructions: 'Analise fluxos e proponha melhorias de usabilidade.', layerSlug: 'discovery', posX: 120, posY: 160 },
      { slug: 'lumen', name: 'Lumen', role: 'UI Designer', roleSlug: 'ui-designer', avatar: 'lumen', modelTier: 'advanced', extraInstructions: 'Crie interfaces limpas com ótima hierarquia visual.', layerSlug: 'craft', posX: 360, posY: 80 },
      { slug: 'quill', name: 'Quill', role: 'UX Writer', roleSlug: 'ux-writer', avatar: 'quill', modelTier: 'basic', extraInstructions: 'Revise títulos, botões e estados vazios.', layerSlug: 'craft', posX: 360, posY: 240 },
      { slug: 'vigil', name: 'Vigil', role: 'QA Visual', roleSlug: 'visual-qa', avatar: 'vigil', modelTier: 'intermediate', extraInstructions: 'Garanta contraste, alinhamento e consistência.', layerSlug: 'polish', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'research',
    autoScanGraph: true,
    flowName: 'Pesquisa & Análise',
    flowInstructions: 'Investigar, sintetizar evidências e validar conclusões.',
    roles: [
      { slug: 'lead-researcher', name: 'Pesquisador Líder', description: 'Define perguntas, escopo e fontes.', instructions: 'Organize o plano de investigação e priorize fontes confiáveis.' },
      { slug: 'analyst', name: 'Analista', description: 'Compara alternativas, prós, contras e riscos.', instructions: 'Sintetize descobertas em tabelas e recomendações objetivas.' },
      { slug: 'reviewer', name: 'Revisor', description: 'Checa lacunas, viés e qualidade da síntese.', instructions: 'Aponte premissas não verificadas e revise a clareza final.' },
    ],
    layers: [
      { slug: 'scope', name: 'Escopo', kind: 'planejar', position: 0, description: 'Perguntas e plano de pesquisa.' },
      { slug: 'analyze', name: 'Síntese', kind: 'implementar', position: 1, description: 'Levantamento e análise.' },
      { slug: 'verify', name: 'Revisão', kind: 'revisar', position: 2, description: 'Validação das evidências.' },
    ],
    agents: [
      { slug: 'scout', name: 'Scout', role: 'Pesquisador Líder', roleSlug: 'lead-researcher', avatar: 'scout', modelTier: 'intermediate', extraInstructions: 'Mapeie fontes e estruture a investigação.', layerSlug: 'scope', posX: 120, posY: 160 },
      { slug: 'argo', name: 'Argo', role: 'Analista', roleSlug: 'analyst', avatar: 'argo', modelTier: 'advanced', extraInstructions: 'Compare opções com clareza e rigor técnico.', layerSlug: 'analyze', posX: 360, posY: 160 },
      { slug: 'vigil', name: 'Vigil', role: 'Revisor', roleSlug: 'reviewer', avatar: 'vigil', modelTier: 'intermediate', extraInstructions: 'Verifique fatos, consistência e clareza.', layerSlug: 'verify', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'ops',
    autoScanGraph: false,
    flowName: 'Operações & SRE',
    flowInstructions: 'Planejar mudanças seguras, executar automações e auditar riscos.',
    roles: [
      { slug: 'sre-lead', name: 'SRE Lead', description: 'Confiabilidade, observabilidade e plano de rollback.', instructions: 'Priorize segurança operacional e planos de reversão claros.' },
      { slug: 'infra-eng', name: 'Engenheiro de Infra', description: 'CI/CD, containers, scripts e automações.', instructions: 'Implemente mudanças reprodutíveis e documentadas.' },
      { slug: 'auditor', name: 'Auditor', description: 'Segurança, permissões e validação pós-mudança.', instructions: 'Verifique vazamentos de segredos, permissões e logs.' },
    ],
    layers: [
      { slug: 'plan', name: 'Plano', kind: 'planejar', position: 0, description: 'Impacto e rollback.' },
      { slug: 'execute', name: 'Execução', kind: 'implementar', position: 1, description: 'Automação e infra.' },
      { slug: 'audit', name: 'Auditoria', kind: 'revisar', position: 2, description: 'Verificação de segurança.' },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', role: 'SRE Lead', roleSlug: 'sre-lead', avatar: 'argo', modelTier: 'advanced', extraInstructions: 'Avalie riscos, métricas e plano de rollback.', layerSlug: 'plan', posX: 120, posY: 160 },
      { slug: 'flint', name: 'Flint', role: 'Engenheiro de Infra', roleSlug: 'infra-eng', avatar: 'flint', modelTier: 'intermediate', extraInstructions: 'Automatize com scripts limpos e idempotentes.', layerSlug: 'execute', posX: 360, posY: 160 },
      { slug: 'vigil', name: 'Vigil', role: 'Auditor', roleSlug: 'auditor', avatar: 'vigil', modelTier: 'advanced', extraInstructions: 'Audite segurança, permissões e estabilidade.', layerSlug: 'audit', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'content',
    autoScanGraph: false,
    flowName: 'Editorial',
    flowInstructions: 'Planejar pauta, redigir conteúdo e revisar tom e SEO.',
    roles: [
      { slug: 'strategist', name: 'Estrategista', description: 'Público, posicionamento e pauta.', instructions: 'Defina objetivo, público-alvo e estrutura de cada peça.' },
      { slug: 'copywriter', name: 'Redator', description: 'Artigos, landing pages e documentação.', instructions: 'Escreva com clareza, ritmo e foco no benefício ao usuário.' },
      { slug: 'editor', name: 'Editor', description: 'Revisão de tom, clareza e SEO.', instructions: 'Elimine excessos e garanta consistência de voz.' },
    ],
    layers: [
      { slug: 'brief', name: 'Briefing', kind: 'planejar', position: 0, description: 'Pauta e posicionamento.' },
      { slug: 'draft', name: 'Redação', kind: 'implementar', position: 1, description: 'Produção do texto.' },
      { slug: 'edit', name: 'Edição', kind: 'revisar', position: 2, description: 'Revisão final.' },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', role: 'Estrategista', roleSlug: 'strategist', avatar: 'argo', modelTier: 'advanced', extraInstructions: 'Alinhe pauta e proposta de valor.', layerSlug: 'brief', posX: 120, posY: 160 },
      { slug: 'quill', name: 'Quill', role: 'Redator', roleSlug: 'copywriter', avatar: 'quill', modelTier: 'intermediate', extraInstructions: 'Produza texto direto, envolvente e claro.', layerSlug: 'draft', posX: 360, posY: 160 },
      { slug: 'scout', name: 'Scout', role: 'Editor', roleSlug: 'editor', avatar: 'scout', modelTier: 'basic', extraInstructions: 'Revise clareza, precisão e escaneabilidade.', layerSlug: 'edit', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'general',
    autoScanGraph: false,
    flowName: 'Fluxo principal',
    flowInstructions: 'Planejar, executar e revisar entregas de forma enxuta.',
    roles: [
      { slug: 'coordinator', name: 'Coordenador', description: 'Organiza escopo, prioridades e plano.', instructions: 'Estruture o pedido em passos objetivos.' },
      { slug: 'specialist', name: 'Especialista', description: 'Executa as entregas principais.', instructions: 'Resolva a demanda com foco e simplicidade.' },
      { slug: 'reviewer', name: 'Revisor', description: 'Valida o resultado antes de concluir.', instructions: 'Revise qualidade e aderência ao objetivo.' },
    ],
    layers: [
      { slug: 'plan', name: 'Planejamento', kind: 'planejar', position: 0, description: 'Organização inicial.' },
      { slug: 'exec', name: 'Execução', kind: 'implementar', position: 1, description: 'Trabalho principal.' },
      { slug: 'review', name: 'Revisão', kind: 'revisar', position: 2, description: 'Checagem final.' },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', role: 'Coordenador', roleSlug: 'coordinator', avatar: 'argo', modelTier: 'advanced', extraInstructions: 'Planeje antes de executar.', layerSlug: 'plan', posX: 120, posY: 160 },
      { slug: 'flint', name: 'Flint', role: 'Especialista', roleSlug: 'specialist', avatar: 'flint', modelTier: 'intermediate', extraInstructions: 'Entregue com clareza e qualidade.', layerSlug: 'exec', posX: 360, posY: 160 },
      { slug: 'vigil', name: 'Vigil', role: 'Revisor', roleSlug: 'reviewer', avatar: 'vigil', modelTier: 'intermediate', extraInstructions: 'Confira se tudo atende ao pedido.', layerSlug: 'review', posX: 600, posY: 160 },
    ],
  },
]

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
