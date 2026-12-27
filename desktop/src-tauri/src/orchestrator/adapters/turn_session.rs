use crate::providers::CommandInvocation;

// Como um turno avulso usa a sessão do provedor: o padrão é abrir uma nova e descartá-la no fim.
#[derive(Clone, Copy, Default)]
pub struct TurnSession<'a> {
    pub resume: Option<&'a str>,
    pub keep: bool,
    pub command: Option<&'a CommandInvocation>,
}
