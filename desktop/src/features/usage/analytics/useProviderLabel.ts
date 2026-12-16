import { useProviders } from '../../providers/useProviders'

// Provedores removidos da configuração continuam nos dados históricos com o id cru.
export function useProviderLabel() {
  const providers = useProviders()
  return (id: string): string => providers.providers.find((provider) => provider.id === id)?.label ?? id
}
