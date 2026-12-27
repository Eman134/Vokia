use tokio::io::BufReader;

use super::LossyLines;

#[tokio::test]
async fn byte_invalido_nao_encerra_a_leitura_e_a_ultima_linha_sem_quebra_chega() {
    let bytes: &[u8] = b"um\r\n\xff\xfedois\n\ntres";
    let mut lines = LossyLines::new(BufReader::new(bytes));
    let mut read = Vec::new();
    while let Some(line) = lines.next_line().await.unwrap() {
        read.push(line);
    }
    assert_eq!(read, ["um", "\u{fffd}\u{fffd}dois", "", "tres"]);
}
