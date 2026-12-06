//! Background engine thread. The UI never blocks on search: it sends
//! [`Request`]s over a channel and receives [`Response`]s, with each search
//! carrying its own cancellation flag. The worker owns the engine and its
//! multi-GB transposition table.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

use chess_engine::{Engine, Limits, Position, SearchInfo, SearchResult};

/// What a search is for: the bot's move, or a hint for the human.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    BotMove,
    Hint,
}

pub struct SearchJob {
    pub id: u64,
    pub purpose: Purpose,
    pub pos: Position,
    pub history: Vec<u64>,
    pub depth: u32,
    /// Most time to spend (the bot playing with a clock).
    pub movetime: Option<std::time::Duration>,
    pub threads: usize,
    pub stop: Arc<AtomicBool>,
}

pub enum Request {
    Search(Box<SearchJob>),
    Shutdown,
}

#[derive(Debug)]
pub enum Response {
    Info { id: u64, info: SearchInfo },
    Done { id: u64, purpose: Purpose, result: SearchResult },
}

pub struct EngineConfig {
    pub hash_mb: usize,
    pub threads: usize,
}

pub struct EngineHandle {
    tx: Sender<Request>,
    rx: Receiver<Response>,
    thread: Option<JoinHandle<()>>,
    next_id: u64,
    nodes: Arc<AtomicU64>,
}

impl EngineHandle {
    /// Spawn the worker. `wake` is called after every response (the UI
    /// passes `ctx.request_repaint`).
    pub fn spawn(cfg: EngineConfig, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, worker_rx) = mpsc::channel::<Request>();
        let (worker_tx, rx) = mpsc::channel::<Response>();
        // The engine (and its table) is built here and moved into the worker,
        // keeping a handle on its live node counter for the UI.
        let engine = Engine::new(cfg.hash_mb, cfg.threads);
        let nodes = engine.node_counter();
        let thread = std::thread::Builder::new()
            .name("chess-engine".into())
            .spawn(move || worker(engine, worker_rx, worker_tx, wake))
            .expect("spawn engine thread");
        EngineHandle { tx, rx, thread: Some(thread), next_id: 1, nodes }
    }

    /// Positions searched so far by the running (or most recent) search.
    pub fn nodes_searched(&self) -> u64 {
        self.nodes.load(Ordering::Relaxed)
    }

    pub fn next_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn send(&self, r: Request) {
        let _ = self.tx.send(r);
    }

    pub fn try_recv(&self) -> Option<Response> {
        self.rx.try_recv().ok()
    }

    /// Stop the worker, waiting for it to finish.
    pub fn shutdown(&mut self) {
        let _ = self.tx.send(Request::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.shutdown();
        }
    }
}

fn worker(mut engine: Engine, rx: Receiver<Request>, tx: Sender<Response>, wake: impl Fn()) {
    let send = |r: Response| {
        let _ = tx.send(r);
        wake();
    };
    while let Ok(req) = rx.recv() {
        match req {
            Request::Search(job) => {
                if job.stop.load(Ordering::Relaxed) {
                    continue; // cancelled before it started
                }
                engine.set_threads(job.threads);
                let id = job.id;
                let result = engine.search(
                    &job.pos,
                    &job.history,
                    &Limits { movetime: job.movetime, ..Limits::depth(job.depth) },
                    &job.stop,
                    |info| {
                        send(Response::Info { id, info: info.clone() });
                    },
                );
                send(Response::Done { id, purpose: job.purpose, result });
            }
            Request::Shutdown => break,
        }
    }
}
