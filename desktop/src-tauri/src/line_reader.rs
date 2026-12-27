use tokio::io::{AsyncBufRead, AsyncBufReadExt};

// Linhas de um processo externo. Byte fora do UTF-8 vira `�` em vez de erro: com `lines()`, uma única linha torta
// encerraria a leitura e o processo inteiro passaria por morto.
pub struct LossyLines<R> {
    reader: R,
    buffer: Vec<u8>,
}

impl<R: AsyncBufRead + Unpin> LossyLines<R> {
    pub fn new(reader: R) -> Self {
        Self { reader, buffer: Vec::new() }
    }

    // O trecho já lido fica no buffer: cancelar a espera no meio de uma linha não perde o começo dela.
    pub async fn next_line(&mut self) -> std::io::Result<Option<String>> {
        if self.reader.read_until(b'\n', &mut self.buffer).await? == 0 && self.buffer.is_empty() {
            return Ok(None);
        }
        let line = String::from_utf8_lossy(&self.buffer).trim_end_matches(['\r', '\n']).to_string();
        self.buffer.clear();
        Ok(Some(line))
    }
}

#[cfg(test)]
#[path = "../tests/line_reader_tests.rs"]
mod tests;
