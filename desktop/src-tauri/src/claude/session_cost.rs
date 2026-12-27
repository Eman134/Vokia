// A CLI informa em `total_cost_usd` o acumulado do processo; cada turno custa só a diferença.
#[derive(Debug, Default)]
pub(super) struct SessionCost {
    total_usd: f64,
}

impl SessionCost {
    pub(super) fn turn_cost(&mut self, reported_total_usd: f64) -> f64 {
        let previous = std::mem::replace(&mut self.total_usd, reported_total_usd);
        // Acumulado menor que o anterior: a CLI zerou a contagem, então o valor já é só deste turno.
        if reported_total_usd < previous { reported_total_usd } else { reported_total_usd - previous }
    }
}
