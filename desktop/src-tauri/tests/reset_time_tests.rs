use super::*;

fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Local> {
    Local.with_ymd_and_hms(year, month, day, hour, minute, 0).earliest().expect("horário local válido")
}

fn resets(text: &str, now: DateTime<Local>) -> Option<(LimitName, DateTime<Local>)> {
    usage_limit_from_message(text, now)
        .map(|limit| (limit.window, Local.timestamp_opt(i64::try_from(limit.resets_at).unwrap(), 0).unwrap()))
}

#[test]
fn hora_ainda_hoje_renova_hoje_na_janela_de_5_horas() {
    let found = resets("You've hit your limit · resets 3pm (America/Sao_Paulo)", at(2026, 12, 5, 10, 0));

    assert_eq!(found, Some((LimitName::FiveHour, at(2026, 12, 5, 15, 0))));
}

#[test]
fn hora_que_ja_passou_renova_amanha() {
    let found = resets("limit reached ∙ resets 3pm", at(2026, 12, 5, 16, 0));

    assert_eq!(found, Some((LimitName::FiveHour, at(2026, 12, 6, 15, 0))));
}

#[test]
fn minutos_e_meio_dia_e_meia_noite() {
    let now = at(2026, 12, 5, 8, 0);

    assert_eq!(resets("resets 3:30pm", now).map(|r| r.1), Some(at(2026, 12, 5, 15, 30)));
    assert_eq!(resets("resets 12pm", now).map(|r| r.1), Some(at(2026, 12, 5, 12, 0)));
    assert_eq!(resets("resets 12am", now).map(|r| r.1), Some(at(2026, 12, 6, 0, 0)));
    assert_eq!(resets("resets 15:00", now).map(|r| r.1), Some(at(2026, 12, 5, 15, 0)));
}

#[test]
fn data_com_hora_vira_janela_semanal() {
    let found = resets("You've hit your weekly limit · resets Dec 9 at 2pm", at(2026, 12, 5, 10, 0));

    assert_eq!(found, Some((LimitName::SevenDay, at(2026, 12, 9, 14, 0))));
}

#[test]
fn data_ja_passada_neste_ano_vai_para_o_proximo() {
    let found = resets("resets Jan 2, 9am", at(2026, 12, 5, 10, 0));

    assert_eq!(found, Some((LimitName::SevenDay, at(2027, 1, 2, 9, 0))));
}

#[test]
fn texto_sem_horario_ou_com_horario_invalido_nao_gera_data() {
    let now = at(2026, 12, 5, 10, 0);

    assert_eq!(resets("You've hit your limit", now), None);
    assert_eq!(resets("resets soon", now), None);
    assert_eq!(resets("resets 13pm", now), None);
    assert_eq!(resets("resets Feb 31 at 2pm", now), None);
}
