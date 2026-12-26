use super::BuildQuota;

// Falhas possíveis: a variável não chega ao cargo com nome que ele lê; vagas perdidas nunca voltam;
// a reposição cria vagas além do limite.
#[test]
fn lost_slots_return_without_exceeding_the_limit() {
    let quota = BuildQuota::create().expect("máquina de teste com mais de uma CPU");
    assert_eq!(quota.env.0, "CARGO_MAKEFLAGS");
    assert!(quota.env.1.contains("--jobserver-auth="), "{}", quota.env.1);

    quota.client.acquire_raw().unwrap();
    assert!(quota.has_missing_slots());

    quota.refill();
    assert!(!quota.has_missing_slots());
    assert_eq!(quota.client.available().unwrap(), quota.shared_slots);
}
