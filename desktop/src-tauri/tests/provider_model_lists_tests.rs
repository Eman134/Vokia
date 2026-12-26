use super::{parse_claude_initialize_models, parse_models_lines};

#[test]
fn parses_agy_and_gemini_model_lists_without_noise() {
    let agy_out = "Fetching available models...\ngemini-4-neon-high\tGemini 4 Neon (High)\ngemini-4-hydrogen-medium\tGemini 4 Hydrogen (Medium)\n";
    assert_eq!(
        parse_models_lines(agy_out),
        vec!["gemini-4-neon-high", "gemini-4-hydrogen-medium"]
    );

    let gemini_out = "Loaded cached credentials.\nAvailable Gemini Models:\n\nauto (Auto)\n  Description:   Let Gemini CLI decide\n  Context limit: 1.048.576 input tokens\n\ngemini-2.5-pro (gemini-2.5-pro)\n  Context limit: 1.048.576 input tokens\n";
    assert_eq!(
        parse_models_lines(gemini_out),
        vec!["auto", "gemini-2.5-pro"]
    );
}

#[test]
fn parses_claude_initialize_control_response() {
    let line = r#"{"type":"control_response","response":{"subtype":"success","request_id":"vokia-init","response":{"models":[{"value":"default","resolvedModel":"claude-sonnet-5-5"},{"value":"haiku","resolvedModel":"claude-haiku-5-5"},{"value":"opus","resolvedModel":"claude-opus-5-5"}]}}}"#;
    assert_eq!(
        parse_claude_initialize_models(line),
        Some(vec![
            "claude-sonnet-5-5".to_string(),
            "haiku".to_string(),
            "opus".to_string(),
        ])
    );
}
