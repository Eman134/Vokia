// Etapa 50B. Resposta de list_agents com os cinco agentes iniciais, igual ao que o backend devolve em dados novos.
// As suítes com IPC stubado usam este módulo; o E2E do app real compara com invoke('list_agents') para o stub não divergir.
const CLI = 'claude'
const MODEL = 'haiku'

export const TEAM_AGENTS = [
  { id: 'ember', name: 'Ember', role: 'Orquestrador geral', avatar: 'ember', builtin: true },
  { id: 'axiom', name: 'Axiom', role: 'Tech Lead', avatar: 'quarzo', builtin: true },
  { id: 'vexa', name: 'Vexa', role: 'Frontend Developer', avatar: 'lume', builtin: true },
  { id: 'kairo', name: 'Kairo', role: 'Backend Developer', avatar: 'vesper', builtin: false },
  { id: 'sentry', name: 'Sentry', role: 'QA Engineer', avatar: 'selene', builtin: false },
  { id: 'oracle', name: 'Oracle', role: 'Researcher', avatar: 'ambar-ouro', builtin: false },
].map(({ id, name, role, avatar, builtin }) => ({ id, name, role, avatar, cli: CLI, model: MODEL, builtin }))

export const TEAM_NAMES = TEAM_AGENTS.map((agent) => agent.name)
export const TEAM_LISTING = { agents: TEAM_AGENTS, presets: [] }
export const TEAM_LISTING_JS = JSON.stringify(TEAM_LISTING)
