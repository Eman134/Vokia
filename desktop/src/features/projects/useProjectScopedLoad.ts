import { watch } from 'vue'
import { useProjects } from './useProjects'

// Recarrega na troca de projeto. `isCurrent` fica falso quando outra carga ou outro projeto tomou o lugar desta:
// quem carrega confere antes de gravar, e a resposta atrasada é descartada.
export function useProjectScopedLoad<T>(
  run: (projectId: number | undefined, isCurrent: () => boolean) => Promise<T>,
  options: { immediate?: boolean } = {},
): () => Promise<T> {
  const projects = useProjects()
  let latest = 0

  function load(): Promise<T> {
    const sequence = (latest += 1)
    const projectId = projects.selected?.id
    return run(projectId, () => sequence === latest && projects.selected?.id === projectId)
  }

  watch(
    () => projects.selected?.id,
    () => void load(),
    { immediate: options.immediate },
  )
  return load
}
