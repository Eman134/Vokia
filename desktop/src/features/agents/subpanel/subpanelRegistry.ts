import type { Component } from 'vue'
import AdvancedSubpanel from './AdvancedSubpanel.vue'
import ArtifactsSubpanel from './ArtifactsSubpanel.vue'
import AvatarSubpanel from './AvatarSubpanel.vue'
import BackupSubpanel from './BackupSubpanel.vue'
import ChatColorSubpanel from './ChatColorSubpanel.vue'
import ExportSubpanel from './ExportSubpanel.vue'
import FoldersSubpanel from './FoldersSubpanel.vue'
import InfoSubpanels from './InfoSubpanels.vue'
import InstructionsSubpanel from './InstructionsSubpanel.vue'
import MemoriesSubpanel from './MemoriesSubpanel.vue'
import NotificationsSubpanel from './NotificationsSubpanel.vue'
import SkillsSubpanel from './SkillsSubpanel.vue'
import type { AgentSubpanelId } from './subpanelTypes'

interface SubpanelView {
  component: Component
  props?: Record<string, unknown>
}

// Cada seção da ficha do agente desenha um componente; as só informativas compartilham um, escolhido por `kind`.
export const SUBPANEL_VIEWS: Record<AgentSubpanelId, SubpanelView> = {
  avatar: { component: AvatarSubpanel },
  backup: { component: BackupSubpanel },
  chatColor: { component: ChatColorSubpanel },
  instructions: { component: InstructionsSubpanel },
  memories: { component: MemoriesSubpanel },
  skills: { component: SkillsSubpanel },
  files: { component: InfoSubpanels, props: { kind: 'files' } },
  artifacts: { component: ArtifactsSubpanel },
  routines: { component: InfoSubpanels, props: { kind: 'routines' } },
  mcp: { component: InfoSubpanels, props: { kind: 'mcp' } },
  export: { component: ExportSubpanel },
  permissions: { component: InfoSubpanels, props: { kind: 'permissions' } },
  folders: { component: FoldersSubpanel },
  advanced: { component: AdvancedSubpanel },
  notifications: { component: NotificationsSubpanel },
}
