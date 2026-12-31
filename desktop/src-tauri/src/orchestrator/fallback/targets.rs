// Alvos de um turno, na ordem de tentativa, antes de qualquer filtro de disponibilidade.
use crate::agents::AgentProfile;
use crate::providers::{ModelTier, ProviderRegistry};

use super::super::economy::EconomyLevel;
use super::candidates::resolve_model_for_provider;
use super::model::{LlmTarget, TemporaryOverride};

// Quanto o usuário fixou o alvo: decide o que o modo Econômico e a rota da etapa podem trocar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pin {
    Open,
    // Modelo do perfil de um agente manual no modo Econômico.
    Profile,
    // Modelo econômico que o usuário escolheu para o agente.
    Economy,
}

pub(super) struct RawTarget {
    pub cli: String,
    pub tier: Option<ModelTier>,
    pub model: String,
    pub effort: Option<String>,
    pub command: Option<String>,
    pub pin: Pin,
}

impl RawTarget {
    fn open(target: &LlmTarget, tier: Option<ModelTier>) -> Self {
        Self {
            cli: target.cli.clone(),
            tier,
            model: target.model.clone().unwrap_or_default(),
            effort: target.reasoning_effort.clone(),
            command: None,
            pin: Pin::Open,
        }
    }
}

// Modelo econômico que vale agora: agente manual, modo Econômico e provedor cadastrado e habilitado.
pub(crate) fn economy_target<'a>(
    profile: &'a AgentProfile,
    providers: &ProviderRegistry,
    level: EconomyLevel,
) -> Option<&'a LlmTarget> {
    profile.economy_model.as_ref().filter(|target| {
        level == EconomyLevel::Economic
            && !profile.follow_default_llm
            && providers.get(&target.cli).is_ok_and(|provider| provider.enabled)
    })
}

pub(super) struct TargetSources<'a> {
    pub profile: &'a AgentProfile,
    pub providers: &'a ProviderRegistry,
    pub global_active: Option<&'a LlmTarget>,
    pub global_fallback: &'a [LlmTarget],
    pub temporary: Option<TemporaryOverride>,
    pub level: EconomyLevel,
}

impl TargetSources<'_> {
    pub(super) fn raw_targets(self) -> Vec<RawTarget> {
        let economy = self.economy_main_target();
        let main = self.profile_target();
        let global = self.followed_global();
        let requested_tier = self.requested_tier();
        let temporary = self.temporary.as_ref().map(|active| self.temporary_target(active));
        let profile = self.profile;
        let fallbacks = profile.fallback.iter().map(|target| RawTarget::open(target, target.model_tier));
        let global_fallbacks = self.global_fallback.iter().map(|target| {
            let without_model = target.model.as_deref().is_none_or(str::is_empty);
            RawTarget::open(target, target.model_tier.or_else(|| without_model.then_some(requested_tier).flatten()))
        });
        temporary
            .into_iter()
            .chain(global)
            .chain(economy)
            .chain([main])
            .chain(fallbacks)
            .chain(global_fallbacks)
            .collect()
    }

    fn economy_main_target(&self) -> Option<RawTarget> {
        let profile = self.profile;
        let target = economy_target(profile, self.providers, self.level)?;
        // O comando próprio do agente é do provedor do perfil; outro provedor usa o padrão dele.
        let command = (target.cli == profile.cli).then(|| profile.command.clone());
        Some(RawTarget { command, pin: Pin::Economy, ..RawTarget::open(target, target.model_tier) })
    }

    fn profile_target(&self) -> RawTarget {
        let profile = self.profile;
        RawTarget {
            cli: profile.cli.clone(),
            tier: profile.model_tier,
            model: profile.model.clone(),
            effort: profile.reasoning_effort.clone(),
            command: Some(profile.command.clone()),
            pin: self.profile_pin(),
        }
    }

    fn profile_pin(&self) -> Pin {
        if self.level == EconomyLevel::Economic && !self.profile.follow_default_llm {
            Pin::Profile
        } else {
            Pin::Open
        }
    }

    fn temporary_target(&self, active: &TemporaryOverride) -> RawTarget {
        RawTarget {
            cli: active.cli.clone(),
            tier: active.model_tier,
            model: active.model.clone(),
            effort: active.reasoning_effort.clone(),
            command: Some(active.command.clone()),
            // O desvio para o modelo do perfil continua fora do teto, como na primeira tentativa.
            pin: if self.runs_profile_model(active) { self.profile_pin() } else { Pin::Open },
        }
    }

    fn runs_profile_model(&self, active: &TemporaryOverride) -> bool {
        let profile = self.profile;
        active.cli == profile.cli
            && self.providers.get(&profile.cli).is_ok_and(|provider| {
                let effort =
                    provider.effort_or_default(profile.reasoning_effort.clone(), profile.model_tier, &profile.model);
                let base = resolve_model_for_provider(&provider, profile.model_tier, &profile.model);
                active.model == provider.resolve_model_with_effort(&base, effort.as_deref())
            })
    }

    fn followed_global(&self) -> Option<RawTarget> {
        let global = self.global_active.filter(|_| self.profile.follow_default_llm)?;
        // O nível escolhido no agente vale sobre o modelo fixo do provedor global, se o provedor tem modelo nesse nível.
        let has_model = |tier: &ModelTier| {
            self.providers.get(&global.cli).is_ok_and(|provider| !provider.tiers.get(*tier).trim().is_empty())
        };
        let mut target = RawTarget::open(global, self.profile.model_tier.or(global.model_tier));
        if self.profile.model_tier.filter(has_model).is_some() {
            target.model = String::new();
        }
        Some(target)
    }

    fn requested_tier(&self) -> Option<ModelTier> {
        match self.global_active {
            Some(global) if self.profile.follow_default_llm => self.profile.model_tier.or(global.model_tier),
            _ => self.profile.model_tier,
        }
    }
}

// Um modelo grátis por provedor da lista, na frente dela.
pub(super) fn free_targets(targets: &[RawTarget], providers: &ProviderRegistry) -> Vec<RawTarget> {
    targets
        .iter()
        .filter_map(|target| {
            let provider = providers.get(&target.cli).ok().filter(|provider| provider.enabled)?;
            Some(RawTarget {
                cli: target.cli.clone(),
                tier: None,
                model: provider.free_models.first()?.clone(),
                effort: target.effort.clone(),
                command: None,
                pin: Pin::Open,
            })
        })
        .collect()
}
