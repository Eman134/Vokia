import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import {
  deleteProject,
  listProjects,
  pinProject,
  selectProject,
  setPermissionLevel,
  updateProject,
  type PermissionLevel,
  type Project,
  type ProjectEdit,
} from './projectsApi'

export const useProjects = defineStore('projects', () => {
  const projects = ref<Project[]>([])
  const loaded = ref(false)
  const selected = computed(() => projects.value.find((project) => project.selected) ?? null)
  const pinned = computed(() => projects.value.find((project) => project.pinned) ?? null)

  async function load(): Promise<void> {
    projects.value = await listProjects()
    loaded.value = true
  }

  async function select(id: number): Promise<void> {
    await selectProject(id)
    await load()
  }

  async function update(id: number, input: ProjectEdit): Promise<void> {
    await updateProject(id, input)
    await load()
  }

  async function remove(id: number): Promise<void> {
    await deleteProject(id)
    await load()
  }

  async function pin(id: number | null): Promise<void> {
    await pinProject(id)
    await load()
  }

  async function setPermission(id: number, level: PermissionLevel): Promise<void> {
    await setPermissionLevel(id, level)
    await load()
  }

  function touchActivity(id: number, time: number): void {
    const project = projects.value.find((candidate) => candidate.id === id)
    if (project && time > (project.lastActivityAt ?? 0)) project.lastActivityAt = time
  }

  return { projects, loaded, selected, pinned, load, select, update, remove, pin, setPermission, touchActivity }
})

export function registerProjectEvents(): void {
  onEvent('projects-changed', () => void useProjects().load())
  onEvent('message', (event) => {
    if (event.from === 'user' && event.projectId !== null) {
      useProjects().touchActivity(event.projectId, event.time)
    }
  })
}
