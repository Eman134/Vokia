// O Node 24 não completa import relativo sem extensão (identityFamilies.ts importa './avatarProfiles'):
// este hook tenta ".ts" quando a resolução falha. Importe este módulo antes dos imports dinâmicos dos .ts de produção.
import { register } from 'node:module'

const TS_FALLBACK_HOOK = `export async function resolve(specifier, context, nextResolve) {
  try {
    return await nextResolve(specifier, context)
  } catch (error) {
    if (error.code === 'ERR_MODULE_NOT_FOUND' && specifier.startsWith('.')) return nextResolve(specifier + '.ts', context)
    throw error
  }
}`

register(`data:text/javascript,${encodeURIComponent(TS_FALLBACK_HOOK)}`, import.meta.url)
