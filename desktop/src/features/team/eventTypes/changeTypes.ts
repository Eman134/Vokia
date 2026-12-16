export interface VokiaBacklogChanged {
  type: 'backlog-changed'
  projectId: number
}

export interface VokiaArtifactsChanged {
  type: 'artifacts-changed'
  projectId: number
}

export interface VokiaOrchestrationChanged {
  type: 'orchestration-changed'
}

export interface VokiaProjectsChanged {
  type: 'projects-changed'
}

export interface VokiaLearningSuggestionsChanged {
  type: 'learning-suggestions-changed'
  projectId: number
  pendingCount: number
  newCount: number
}
