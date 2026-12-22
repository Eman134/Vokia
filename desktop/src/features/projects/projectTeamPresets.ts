import { applyImportBundle } from '../portability/portabilityApi'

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
  extraInstructions: string
  layerSlug: string
  posX: number
  posY: number
}

export interface ProjectTeamPreset {
  id: ProjectPlaybook
  label: string
  hint: string
  defaultPermission: 'leitura' | 'edicao' | 'liberado'
  autoScanGraph: boolean
  flowName: string
  flowInstructions: string
  roles: PresetRoleDef[]
  agents: PresetAgentDef[]
  layers: { slug: string; name: string; kind: 'planejar' | 'executar' | 'revisar'; position: number; description: string }[]
}

export const PROJECT_TEAM_PRESETS: readonly ProjectTeamPreset[] = [
  {
    id: 'dev',
    label: 'Desenvolvimento',
    hint: 'Tech Lead, Backend, Frontend e QA conectados em fluxo completo.',
    defaultPermission: 'edicao',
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
      { slug: 'build', name: 'Execução', kind: 'executar', position: 1, description: 'Implementação de código.' },
      { slug: 'review', name: 'Revisão & QA', kind: 'revisar', position: 2, description: 'Verificação final.' },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', role: 'Tech Lead', roleSlug: 'tech-lead', avatar: 'argo', extraInstructions: 'Coordene a arquitetura e revise antes de concluir.', layerSlug: 'plan', posX: 120, posY: 160 },
      { slug: 'flint', name: 'Flint', role: 'Desenvolvedor Backend', roleSlug: 'backend-dev', avatar: 'flint', extraInstructions: 'Foque em confiabilidade, tipos e testes unitários.', layerSlug: 'build', posX: 360, posY: 80 },
      { slug: 'lumen', name: 'Lumen', role: 'Desenvolvedor Frontend', roleSlug: 'frontend-dev', avatar: 'lumen', extraInstructions: 'Priorize clareza visual, usabilidade e acessibilidade.', layerSlug: 'build', posX: 360, posY: 240 },
      { slug: 'vigil', name: 'Vigil', role: 'Engenheiro de QA', roleSlug: 'qa-engineer', avatar: 'vigil', extraInstructions: 'Verifique testes, typecheck e possíveis regressões.', layerSlug: 'review', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'design',
    label: 'Design & UI',
    hint: 'Pesquisa UX, UI Designer, UX Writer e QA Visual.',
    defaultPermission: 'edicao',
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
      { slug: 'craft', name: 'Prototipação', kind: 'executar', position: 1, description: 'Criação visual e copy.' },
      { slug: 'polish', name: 'Revisão Visual', kind: 'revisar', position: 2, description: 'Checklist de qualidade visual.' },
    ],
    agents: [
      { slug: 'scout', name: 'Scout', role: 'UX Researcher', roleSlug: 'ux-researcher', avatar: 'scout', extraInstructions: 'Analise fluxos e proponha melhorias de usabilidade.', layerSlug: 'discovery', posX: 120, posY: 160 },
      { slug: 'lumen', name: 'Lumen', role: 'UI Designer', roleSlug: 'ui-designer', avatar: 'lumen', extraInstructions: 'Crie interfaces limpas com ótima hierarquia visual.', layerSlug: 'craft', posX: 360, posY: 80 },
      { slug: 'quill', name: 'Quill', role: 'UX Writer', roleSlug: 'ux-writer', avatar: 'quill', extraInstructions: 'Revise títulos, botões e estados vazios.', layerSlug: 'craft', posX: 360, posY: 240 },
      { slug: 'vigil', name: 'Vigil', role: 'QA Visual', roleSlug: 'visual-qa', avatar: 'vigil', extraInstructions: 'Garanta contraste, alinhamento e consistência.', layerSlug: 'polish', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'research',
    label: 'Pesquisa',
    hint: 'Pesquisador líder, analista e revisor em modo leitura.',
    defaultPermission: 'leitura',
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
      { slug: 'analyze', name: 'Síntese', kind: 'executar', position: 1, description: 'Levantamento e análise.' },
      { slug: 'verify', name: 'Revisão', kind: 'revisar', position: 2, description: 'Validação das evidências.' },
    ],
    agents: [
      { slug: 'scout', name: 'Scout', role: 'Pesquisador Líder', roleSlug: 'lead-researcher', avatar: 'scout', extraInstructions: 'Mapeie fontes e estruture a investigação.', layerSlug: 'scope', posX: 120, posY: 160 },
      { slug: 'argo', name: 'Argo', role: 'Analista', roleSlug: 'analyst', avatar: 'argo', extraInstructions: 'Compare opções com clareza e rigor técnico.', layerSlug: 'analyze', posX: 360, posY: 160 },
      { slug: 'vigil', name: 'Vigil', role: 'Revisor', roleSlug: 'reviewer', avatar: 'vigil', extraInstructions: 'Verifique fatos, consistência e clareza.', layerSlug: 'verify', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'ops',
    label: 'Operações & Infra',
    hint: 'SRE Lead, Infraestrutura e Auditoria de segurança.',
    defaultPermission: 'edicao',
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
      { slug: 'execute', name: 'Execução', kind: 'executar', position: 1, description: 'Automação e infra.' },
      { slug: 'audit', name: 'Auditoria', kind: 'revisar', position: 2, description: 'Verificação de segurança.' },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', role: 'SRE Lead', roleSlug: 'sre-lead', avatar: 'argo', extraInstructions: 'Avalie riscos, métricas e plano de rollback.', layerSlug: 'plan', posX: 120, posY: 160 },
      { slug: 'flint', name: 'Flint', role: 'Engenheiro de Infra', roleSlug: 'infra-eng', avatar: 'flint', extraInstructions: 'Automatize com scripts limpos e idempotentes.', layerSlug: 'execute', posX: 360, posY: 160 },
      { slug: 'vigil', name: 'Vigil', role: 'Auditor', roleSlug: 'auditor', avatar: 'vigil', extraInstructions: 'Audite segurança, permissões e estabilidade.', layerSlug: 'audit', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'content',
    label: 'Conteúdo & Marketing',
    hint: 'Estrategista, Redator e Editor para campanhas e docs.',
    defaultPermission: 'edicao',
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
      { slug: 'draft', name: 'Redação', kind: 'executar', position: 1, description: 'Produção do texto.' },
      { slug: 'edit', name: 'Edição', kind: 'revisar', position: 2, description: 'Revisão final.' },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', role: 'Estrategista', roleSlug: 'strategist', avatar: 'argo', extraInstructions: 'Alinhe pauta e proposta de valor.', layerSlug: 'brief', posX: 120, posY: 160 },
      { slug: 'quill', name: 'Quill', role: 'Redator', roleSlug: 'copywriter', avatar: 'quill', extraInstructions: 'Produza texto direto, envolvente e claro.', layerSlug: 'draft', posX: 360, posY: 160 },
      { slug: 'scout', name: 'Scout', role: 'Editor', roleSlug: 'editor', avatar: 'scout', extraInstructions: 'Revise clareza, precisão e escaneabilidade.', layerSlug: 'edit', posX: 600, posY: 160 },
    ],
  },
  {
    id: 'general',
    label: 'Geral',
    hint: 'Time enxuto com Coordenador, Especialista e Revisor.',
    defaultPermission: 'edicao',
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
      { slug: 'exec', name: 'Execução', kind: 'executar', position: 1, description: 'Trabalho principal.' },
      { slug: 'review', name: 'Revisão', kind: 'revisar', position: 2, description: 'Checagem final.' },
    ],
    agents: [
      { slug: 'argo', name: 'Argo', role: 'Coordenador', roleSlug: 'coordinator', avatar: 'argo', extraInstructions: 'Planeje antes de executar.', layerSlug: 'plan', posX: 120, posY: 160 },
      { slug: 'flint', name: 'Flint', role: 'Especialista', roleSlug: 'specialist', avatar: 'flint', extraInstructions: 'Entregue com clareza e qualidade.', layerSlug: 'exec', posX: 360, posY: 160 },
      { slug: 'vigil', name: 'Vigil', role: 'Revisor', roleSlug: 'reviewer', avatar: 'vigil', extraInstructions: 'Confira se tudo atende ao pedido.', layerSlug: 'review', posX: 600, posY: 160 },
    ],
  },
]

export function presetById(id: ProjectPlaybook): ProjectTeamPreset {
  return PROJECT_TEAM_PRESETS.find((preset) => preset.id === id) ?? PROJECT_TEAM_PRESETS[0]
}

export function buildTeamPresetBundleJson(playbook: ProjectPlaybook): string {
  const preset = presetById(playbook)
  const firstLayer = preset.layers[0]?.slug
  const lastLayer = preset.layers[preset.layers.length - 1]?.slug

  const edges: Array<Record<string, unknown>> = []
  let position = 0

  const byLayer = (slug: string) => preset.agents.filter((a) => a.layerSlug === slug)
  const startAgents = firstLayer ? byLayer(firstLayer) : []
  for (const agent of startAgents) {
    edges.push({
      fromNode: 'start',
      toNode: agent.slug,
      link: 'fluxo',
      syncMode: 'sincrona',
      whenEvent: 'inicio',
      isDefault: true,
      action: 'encaminhar',
      kind: 'sucesso',
      curve: 0,
      instructions: '',
      position: position++,
    })
  }

  for (let i = 0; i < preset.layers.length - 1; i++) {
    const currentAgents = byLayer(preset.layers[i].slug)
    const nextAgents = byLayer(preset.layers[i + 1].slug)
    for (const from of currentAgents) {
      for (const to of nextAgents) {
        edges.push({
          fromNode: from.slug,
          toNode: to.slug,
          link: 'fluxo',
          syncMode: 'sincrona',
          whenEvent: 'concluido',
          isDefault: true,
          action: 'encaminhar',
          kind: 'sucesso',
          curve: 0,
          instructions: '',
          position: position++,
        })
      }
    }
  }

  const endAgents = lastLayer ? byLayer(lastLayer) : []
  for (const agent of endAgents) {
    edges.push({
      fromNode: agent.slug,
      toNode: 'end',
      link: 'fluxo',
      syncMode: 'sincrona',
      whenEvent: 'concluido',
      isDefault: true,
      action: 'finalizar',
      kind: 'sucesso',
      curve: 0,
      instructions: '',
      position: position++,
    })
  }

  const bundle = {
    schema: 'vokia/flow@1',
    exportedAt: new Date().toISOString(),
    appVersion: '0.40.5',
    payload: {
      slug: `preset-${preset.id}`,
      name: preset.flowName,
      leaderAgentSlug: preset.agents[0]?.slug ?? null,
      instructions: preset.flowInstructions,
      finalValidation: 'manual',
      startX: 20,
      startY: 160,
      endX: 780,
      endY: 160,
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
        followDefaultLlm: true,
        fallback: [],
        extraInstructions: agent.extraInstructions,
        extraDirs: [],
      })),
      placements: preset.agents.map((agent) => ({
        agentSlug: agent.slug,
        layerSlug: agent.layerSlug,
        instructions: '',
        maxInstances: 1,
        posX: agent.posX,
        posY: agent.posY,
        criteria: '',
      })),
      gateways: [],
      edges,
    },
  }

  return JSON.stringify(bundle)
}

export async function applyTeamPresetToProject(projectId: number, playbook: ProjectPlaybook): Promise<void> {
  await applyImportBundle(projectId, buildTeamPresetBundleJson(playbook), 'reuse')
}
