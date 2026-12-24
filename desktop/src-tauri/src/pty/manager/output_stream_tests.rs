// Falhas possíveis: tela nova recebe trecho repetido ou perde o que chegou durante a inscrição; rajada vira uma mensagem
// por leitura; produtor rápido enche a memória; tela que não confirma trava o terminal; fim perde o último lote.
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{OutputSink, OutputStream, MAX_PENDING_BYTES, VISIBLE_UNACKED_LIMIT};
use super::super::session::MAX_REPLAY_BYTES;

const MAIN: &str = "main";

fn sink() -> (OutputSink, Receiver<Vec<u8>>) {
    let (sender, receiver) = channel();
    (Box::new(move |bytes| sender.send(bytes).is_ok()), receiver)
}

struct Delivery {
    stream: Arc<OutputStream>,
    finished: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl Delivery {
    fn start(stream: &Arc<OutputStream>) -> Self {
        let finished = Arc::new(AtomicBool::new(false));
        let (worker, done) = (Arc::clone(stream), Arc::clone(&finished));
        let thread = std::thread::spawn(move || worker.deliver_until(&done));
        Self { stream: Arc::clone(stream), finished, thread }
    }

    fn finish(self) {
        self.stream.finish(&self.finished);
        self.thread.join().unwrap();
    }
}

#[test]
fn late_screen_gets_each_byte_once() {
    let stream = Arc::new(OutputStream::default());
    stream.push(b"antes ");
    let (output, received) = sink();
    stream.attach(MAIN, 1, true, output);
    let delivery = Delivery::start(&stream);
    stream.push("depois ção".as_bytes());
    delivery.finish();
    assert_eq!(received.try_iter().flatten().collect::<Vec<u8>>(), "antes depois ção".as_bytes());
}

#[test]
fn burst_is_grouped_and_kept_in_order() {
    let stream = Arc::new(OutputStream::default());
    let (output, received) = sink();
    stream.attach(MAIN, 1, true, output);
    let delivery = Delivery::start(&stream);
    let expected: Vec<u8> = (0..2_000u32).flat_map(|line| format!("linha {line}\n").into_bytes()).collect();
    for line in 0..2_000u32 {
        stream.push(format!("linha {line}\n").as_bytes());
    }
    delivery.finish();
    let batches: Vec<Vec<u8>> = received.try_iter().collect();
    assert!(batches.len() < 200, "{} mensagens para 2000 leituras", batches.len());
    assert_eq!(batches.concat(), expected);
}

#[test]
fn slow_screen_pauses_reading_and_ack_resumes_it() {
    let stream = Arc::new(OutputStream::default());
    let (output, received) = sink();
    stream.attach(MAIN, 1, true, output);
    let delivery = Delivery::start(&stream);
    let total = VISIBLE_UNACKED_LIMIT + MAX_PENDING_BYTES * 3;
    let producer = {
        let stream = Arc::clone(&stream);
        std::thread::spawn(move || (0..total / 4096).for_each(|_| stream.push(&[b'x'; 4096])))
    };
    std::thread::sleep(Duration::from_millis(400));
    assert!(!producer.is_finished(), "a leitura deveria esperar a tela");

    let mut delivered = 0;
    while delivered < total / 4096 * 4096 {
        let batch = received.recv_timeout(Duration::from_secs(4)).expect("o ack deveria liberar a leitura");
        delivered += batch.len();
        stream.ack(1, batch.len());
    }
    producer.join().unwrap();
    delivery.finish();
}

#[test]
fn screen_that_never_acks_does_not_freeze_the_terminal() {
    let stream = Arc::new(OutputStream::default());
    let (output, received) = sink();
    stream.attach(MAIN, 1, true, output);
    let delivery = Delivery::start(&stream);
    let started = Instant::now();
    for _ in 0..(VISIBLE_UNACKED_LIMIT + MAX_PENDING_BYTES * 4) / 4096 {
        stream.push(&[b'x'; 4096]);
    }
    delivery.finish();
    assert!(started.elapsed() < Duration::from_secs(12));
    assert_eq!(received.try_iter().map(|batch| batch.len()).sum::<usize>(), VISIBLE_UNACKED_LIMIT + MAX_PENDING_BYTES * 4);
}

#[test]
fn reattach_replaces_the_window_and_closed_screen_leaves() {
    let stream = OutputStream::default();
    let (first, first_received) = sink();
    let (second, second_received) = sink();
    stream.attach(MAIN, 1, true, first);
    stream.attach(MAIN, 2, true, second);
    // O desligamento atrasado do painel antigo não derruba o novo.
    stream.detach(1);
    stream.push(b"ok");
    stream.lock().flush();
    assert!(first_received.try_recv().is_err());
    assert_eq!(second_received.try_recv().unwrap(), b"ok");

    drop(second_received);
    stream.push(b"fim");
    stream.lock().flush();
    assert!(stream.lock().subscribers.is_empty());
}

#[test]
fn replay_keeps_only_the_end() {
    let stream = OutputStream::default();
    stream.push(&vec![b'a'; MAX_REPLAY_BYTES]);
    stream.push(b"\nfim");
    let replay = stream.replay();
    assert!(replay.len() <= MAX_REPLAY_BYTES);
    assert!(replay.ends_with(b"\nfim"));
}
