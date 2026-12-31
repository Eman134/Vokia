-- Modelo econômico do agente (LlmTarget em JSON); nulo mantém o modelo do perfil.
ALTER TABLE project_agents ADD COLUMN economy_model TEXT;
