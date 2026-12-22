import { ref } from 'vue'
import { defineStore } from 'pinia'

export interface ChannelCategory {
  id: string
  name: string
  channelIds: number[]
}

export const DEFAULT_CATEGORY_ID = 'default'
const STORAGE_PREFIX = 'vokia.workHub.channelCategories.'
const DEFAULT_NAME_PREFIX = `${STORAGE_PREFIX}defaultName.`

function isCategory(value: unknown): value is ChannelCategory {
  const category = value as Partial<ChannelCategory> | null
  return typeof category?.id === 'string' && typeof category.name === 'string' && Array.isArray(category.channelIds)
}

function readCategories(projectId: number): ChannelCategory[] {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(`${STORAGE_PREFIX}${projectId}`) ?? '[]')
    return Array.isArray(parsed) ? parsed.filter(isCategory) : []
  } catch {
    return []
  }
}

function write(key: string, value: string): void {
  try {
    localStorage.setItem(key, value)
  } catch {
    // Sem armazenamento, a organização vale só nesta sessão.
  }
}

// Categorias que o usuário cria para agrupar os canais de cada projeto.
export const useChannelCategories = defineStore('channelCategories', () => {
  const byProject = ref<Record<number, ChannelCategory[]>>({})
  const defaultNames = ref<Record<number, string>>({})

  function categoriesOf(projectId: number): ChannelCategory[] {
    return byProject.value[projectId] ?? readCategories(projectId)
  }

  function save(projectId: number, categories: ChannelCategory[]): void {
    byProject.value = { ...byProject.value, [projectId]: categories }
    write(`${STORAGE_PREFIX}${projectId}`, JSON.stringify(categories))
  }

  function defaultNameOf(projectId: number, fallback: string): string {
    return defaultNames.value[projectId] ?? localStorage.getItem(`${DEFAULT_NAME_PREFIX}${projectId}`)?.trim() ?? fallback
  }

  function create(projectId: number, name: string): void {
    const clean = name.trim()
    if (!clean) return
    save(projectId, [...categoriesOf(projectId), { id: `cat-${crypto.randomUUID()}`, name: clean, channelIds: [] }])
  }

  function rename(projectId: number, categoryId: string, name: string): void {
    const clean = name.trim()
    if (!clean) return
    if (categoryId === DEFAULT_CATEGORY_ID) {
      defaultNames.value = { ...defaultNames.value, [projectId]: clean }
      write(`${DEFAULT_NAME_PREFIX}${projectId}`, clean)
      return
    }
    save(projectId, categoriesOf(projectId).map((category) => (category.id === categoryId ? { ...category, name: clean } : category)))
  }

  function remove(projectId: number, categoryId: string): void {
    save(projectId, categoriesOf(projectId).filter((category) => category.id !== categoryId))
  }

  function moveChannel(projectId: number, channelId: number, targetId: string): void {
    save(
      projectId,
      categoriesOf(projectId).map((category) => {
        const others = category.channelIds.filter((id) => id !== channelId)
        return { ...category, channelIds: category.id === targetId ? [...others, channelId] : others }
      }),
    )
  }

  return { categoriesOf, defaultNameOf, create, rename, remove, moveChannel }
})
