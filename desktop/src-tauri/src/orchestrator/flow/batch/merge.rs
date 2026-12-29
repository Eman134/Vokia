use crate::claude::{TurnActivity, TurnUsage};
use crate::orchestrator::turn_plan::TurnPlan;

pub(in crate::orchestrator) fn merge_batch_usage(usages: &[TurnUsage]) -> Option<TurnUsage> {
    if usages.is_empty() {
        return None;
    }
    let add_u64 = |acc: &mut Option<u64>, val: Option<u64>| {
        if let Some(v) = val {
            *acc = Some(acc.unwrap_or(0).saturating_add(v));
        }
    };
    let max_u64 = |acc: &mut Option<u64>, val: Option<u64>| {
        if let Some(v) = val {
            *acc = Some(acc.map_or(v, |prev| prev.max(v)));
        }
    };
    let mut merged = TurnUsage::default();
    let mut saw_fallback_false = false;
    for usage in usages {
        if merged.provider.is_none() {
            merged.provider = usage
                .provider
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
        if merged.model.is_none() {
            merged.model = usage
                .model
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
        add_u64(&mut merged.input_tokens, usage.input_tokens);
        add_u64(&mut merged.output_tokens, usage.output_tokens);
        add_u64(&mut merged.cached_input_tokens, usage.cached_input_tokens);
        add_u64(&mut merged.cache_write_tokens, usage.cache_write_tokens);
        add_u64(&mut merged.thought_tokens, usage.thought_tokens);
        add_u64(&mut merged.duration_ms, usage.duration_ms);
        add_u64(&mut merged.api_calls, usage.api_calls);
        add_u64(&mut merged.tool_output_bytes, usage.tool_output_bytes);
        max_u64(&mut merged.context_tokens, usage.context_tokens);
        max_u64(&mut merged.context_window, usage.context_window);
        max_u64(&mut merged.over_limit, usage.over_limit);
        if let Some(cost) = usage.cost_usd.filter(|c| c.is_finite()) {
            merged.cost_usd = Some(merged.cost_usd.unwrap_or(0.0) + cost);
        }
        if usage.economy_mode == Some(true) {
            merged.economy_mode = Some(true);
        }
        match usage.is_fallback {
            Some(true) => merged.is_fallback = Some(true),
            Some(false) => saw_fallback_false = true,
            None => {}
        }
    }
    if merged.is_fallback.is_none() && saw_fallback_false {
        merged.is_fallback = Some(false);
    }
    (merged != TurnUsage::default()).then_some(merged)
}

pub(in crate::orchestrator) fn merge_batch_activity(
    activities: &[TurnActivity],
) -> Option<TurnActivity> {
    if activities.is_empty() {
        return None;
    }
    let mut tools = Vec::new();
    let mut thinking_ms: Option<u64> = None;
    let mut thinking_parts: Vec<&str> = Vec::new();
    let mut current_step_label: Option<String> = None;
    let mut merged_plan: Option<TurnPlan> = None;

    for activity in activities {
        tools.extend(activity.tools.iter().cloned());
        if let Some(ms) = activity.thinking_ms {
            thinking_ms = Some(thinking_ms.unwrap_or(0).saturating_add(ms));
        }
        if let Some(text) = activity
            .thinking_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            thinking_parts.push(text);
        }
        if let Some(label) = activity
            .current_step_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            current_step_label = Some(label.to_string());
        }
        if let Some(plan) = activity.plan.as_ref().filter(|p| !p.is_empty()) {
            match &mut merged_plan {
                None => merged_plan = Some(plan.clone()),
                Some(existing) => {
                    if existing.explanation.is_none() {
                        existing.explanation = plan.explanation.clone();
                    }
                    existing.steps.extend(plan.steps.iter().cloned());
                }
            }
        }
    }

    let thinking_text = (!thinking_parts.is_empty()).then(|| thinking_parts.join("\n\n"));
    if tools.is_empty()
        && thinking_ms.is_none()
        && thinking_text.is_none()
        && current_step_label.is_none()
        && merged_plan.is_none()
    {
        return None;
    }
    Some(TurnActivity {
        thinking_ms,
        thinking_text,
        tools,
        current_step_label,
        plan: merged_plan,
        user_reply: None,
        partial_text: None,
    })
}
