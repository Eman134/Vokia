// Mensagens que o usuário manda com o turno em andamento, do lado de quem as entrega ao provedor.
use tokio::sync::mpsc;

// `prompt` é o que o agente recebe agora; `request` é o pedido original, que volta à fila se não for entregue.
#[derive(Clone, Debug)]
pub(crate) struct Steer {
    pub(crate) prompt: String,
    pub(crate) request: String,
}

pub(crate) struct SteerInbox {
    receiver: mpsc::UnboundedReceiver<Steer>,
    taken: Vec<Steer>,
    missed: Vec<String>,
}

impl SteerInbox {
    pub(crate) fn channel() -> (mpsc::UnboundedSender<Steer>, Self) {
        let (sender, receiver) = mpsc::unbounded_channel();
        (sender, Self { receiver, taken: Vec::new(), missed: Vec::new() })
    }

    // Devolve o texto a entregar ao provedor.
    async fn next(&mut self) -> Option<String> {
        let steer = self.receiver.recv().await?;
        let prompt = steer.prompt.clone();
        self.taken.push(steer);
        Some(prompt)
    }

    // O provedor recusou a mensagem ou a devolveu sem ler.
    pub(crate) fn miss(&mut self, prompt: &str) {
        if let Some(index) = self.taken.iter().position(|steer| steer.prompt == prompt) {
            self.missed.push(self.taken.remove(index).request);
        }
    }

    // O que o agente não leu. Num turno que falhou, o que foi entregue sem resposta também se perdeu com ele; as
    // `answered` respostas dadas valem para as entregas mais antigas.
    pub(crate) fn into_undelivered(mut self, turn_failed: bool, answered: usize) -> Vec<String> {
        let mut undelivered = if turn_failed {
            std::mem::take(&mut self.taken).into_iter().skip(answered).map(|steer| steer.request).collect()
        } else {
            Vec::new()
        };
        undelivered.append(&mut self.missed);
        while let Ok(steer) = self.receiver.try_recv() {
            undelivered.push(steer.request);
        }
        undelivered
    }
}

// Sem caixa de entrada, ou com ela fechada, a espera nunca termina: serve de braço de `select!`.
pub(crate) async fn next_steer(inbox: &mut Option<&mut SteerInbox>) -> String {
    if let Some(inbox) = inbox {
        if let Some(prompt) = inbox.next().await {
            return prompt;
        }
    }
    std::future::pending().await
}
