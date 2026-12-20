use serde::Serialize;

const REMOTE_PREFIX: &str = "remote:";
const STAGE_PREFIXES: [(&str, SyncStage); 6] = [
    ("Enumerating objects", SyncStage::Counting),
    ("Counting objects", SyncStage::Counting),
    ("Compressing objects", SyncStage::Compressing),
    ("Writing objects", SyncStage::Writing),
    ("Receiving objects", SyncStage::Receiving),
    ("Resolving deltas", SyncStage::Resolving),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum SyncStage {
    Connecting,
    Counting,
    Compressing,
    Writing,
    Receiving,
    Resolving,
    Remote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SyncStep {
    pub stage: SyncStage,
    pub percent: Option<u8>,
}

impl SyncStep {
    pub(super) fn connecting() -> Self {
        Self { stage: SyncStage::Connecting, percent: None }
    }

    // Linhas de `--progress` do git ("Writing objects:  45% (9/20)"); o que não for etapa conhecida devolve `None`.
    pub(super) fn parse(line: &str) -> Option<Self> {
        let trimmed = line.trim();
        let (from_remote, text) = match trimmed.strip_prefix(REMOTE_PREFIX) {
            Some(rest) => (true, rest.trim_start()),
            None => (false, trimmed),
        };
        let known = STAGE_PREFIXES.iter().find_map(|(prefix, stage)| text.strip_prefix(prefix).map(|rest| (*stage, rest)));
        match known {
            Some((stage, rest)) => Some(Self { stage, percent: percent_before_sign(rest) }),
            None if from_remote => Some(Self { stage: SyncStage::Remote, percent: None }),
            None => None,
        }
    }
}

fn percent_before_sign(text: &str) -> Option<u8> {
    let (head, _) = text.split_once('%')?;
    head.rsplit(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

// Git termina linhas de progresso com `\r` (reescreve a mesma linha), e as demais com `\n`.
#[derive(Default)]
pub(super) struct LineSplitter {
    pending: Vec<u8>,
}

impl LineSplitter {
    pub(super) fn feed(&mut self, chunk: &[u8], mut on_line: impl FnMut(&str)) {
        for &byte in chunk {
            if byte == b'\r' || byte == b'\n' {
                self.flush(&mut on_line);
            } else {
                self.pending.push(byte);
            }
        }
    }

    pub(super) fn finish(&mut self, mut on_line: impl FnMut(&str)) {
        self.flush(&mut on_line);
    }

    fn flush(&mut self, on_line: &mut impl FnMut(&str)) {
        if self.pending.is_empty() {
            return;
        }
        on_line(&String::from_utf8_lossy(&self.pending));
        self.pending.clear();
    }
}
