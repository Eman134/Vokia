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

export interface VokiaPrototypeChanged {
  type: 'prototype-changed'
  projectId: number
  id: string
  frameId?: string
  revision?: number
  author?: string
  focus?: string
}

export interface VokiaPrototypeInspectRequested {
  type: 'prototype-inspect-requested'
  projectId: number
  requestId: string
  id: string
  frameId: string
  html: string
  tokens: Record<string, unknown>
  assets: Record<string, string>
  width: number
  height: number
  screenshot: boolean
}
