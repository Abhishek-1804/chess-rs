//! `chess-cli uci`: the Universal Chess Interface, the standard text protocol
//! chess programs use to talk to engines. Lets any chess GUI or tool use the
//! chess-rs engine.

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use chess_engine::search::mate_in;
use chess_engine::{Color, Engine, Limits, Position, SearchInfo, parse_move};

use chess_rs::MAX_THREADS;

const MAX_HASH: usize = 4096;

struct Uci {
    engine: Arc<Mutex<Engine>>,
    hash: usize,
    threads: usize,
    pos: Position,
    history: Vec<u64>,
    stop: Arc<AtomicBool>,
    search: Option<JoinHandle<()>>,
}

fn score_text(score: i32) -> String {
    match mate_in(score) {
        Some(n) => format!("mate {n}"),
        None => format!("cp {score}"),
    }
}

fn info_line(i: &SearchInfo) -> String {
    let pv: Vec<String> = i.pv.iter().map(|m| m.to_uci()).collect();
    format!(
        "info depth {} seldepth {} score {} nodes {} nps {} time {} hashfull {} pv {}",
        i.depth,
        i.seldepth,
        score_text(i.score),
        i.nodes,
        i.nps(),
        i.time.as_millis(),
        i.hashfull,
        pv.join(" ")
    )
}

impl Uci {
    fn new(hash: usize, threads: usize) -> Self {
        Uci {
            engine: Arc::new(Mutex::new(Engine::new(hash, threads))),
            hash,
            threads,
            pos: Position::startpos(),
            history: Vec::new(),
            stop: Arc::new(AtomicBool::new(false)),
            search: None,
        }
    }

    fn wait(&mut self) {
        if let Some(h) = self.search.take() {
            let _ = h.join();
        }
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.wait();
    }

    fn rebuild(&mut self) {
        self.wait();
        *self.engine.lock().unwrap() = Engine::new(self.hash, self.threads);
    }

    fn set_option(&mut self, args: &[&str]) {
        // setoption name <Name...> value <Value>
        let at = args.iter().position(|&a| a == "value");
        let name = args.get(1..at.unwrap_or(args.len())).unwrap_or_default().join(" ").to_ascii_lowercase();
        let value = at.and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<usize>().ok());
        match (name.as_str(), value) {
            ("hash", Some(v)) => {
                self.hash = v.clamp(1, MAX_HASH);
                self.rebuild();
            }
            ("threads", Some(v)) => {
                self.threads = v.clamp(1, MAX_THREADS);
                self.rebuild();
            }
            ("clear hash", _) => {
                self.wait();
                self.engine.lock().unwrap().clear();
            }
            _ => println!("info string unknown option '{name}'"),
        }
    }

    /// position startpos|fen <FEN> [moves <m1> <m2> ...]
    fn set_position(&mut self, args: &[&str]) -> Result<(), String> {
        let moves_at = args.iter().position(|&a| a == "moves").unwrap_or(args.len());
        let mut pos = match args.first() {
            Some(&"startpos") => Position::startpos(),
            Some(&"fen") => Position::from_fen(&args[1..moves_at].join(" "))?,
            _ => return Err("position needs 'startpos' or 'fen'".into()),
        };
        let mut history = Vec::new();
        for m in args.iter().skip(moves_at + 1) {
            let mv = parse_move(&pos, m)?;
            history.push(pos.hash());
            pos = pos.make_move(mv);
        }
        self.pos = pos;
        self.history = history;
        Ok(())
    }

    fn go(&mut self, args: &[&str]) {
        self.stop();
        self.stop = Arc::new(AtomicBool::new(false));
        let num = |key: &str| -> Option<u64> {
            args.iter().position(|&a| a == key).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok())
        };
        let infinite = args.contains(&"infinite") || args.contains(&"ponder");
        let mut limits = Limits { depth: num("depth").map(|d| d as u32), nodes: num("nodes"), ..Default::default() };
        if let Some(ms) = num("movetime") {
            limits.movetime = Some(Duration::from_millis(ms));
        } else if !infinite {
            let white = self.pos.side_to_move() == Color::White;
            let (time, inc) = if white { (num("wtime"), num("winc")) } else { (num("btime"), num("binc")) };
            if let Some(t) = time {
                let inc = inc.unwrap_or(0);
                let togo = num("movestogo").unwrap_or(30).clamp(1, 50);
                let budget = (t / togo + inc * 3 / 4).min(t / 2).max(10);
                limits.movetime = Some(Duration::from_millis(budget));
            }
        }
        let (engine, pos, history, stop) = (self.engine.clone(), self.pos, self.history.clone(), self.stop.clone());
        self.search = Some(std::thread::spawn(move || {
            let r = engine.lock().unwrap().search(&pos, &history, &limits, &stop, |i| println!("{}", info_line(i)));
            // In infinite mode the answer waits for "stop", as the protocol requires.
            while infinite && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            println!("bestmove {}", r.best_move.map_or("0000".into(), |m| m.to_uci()));
        }));
    }
}

/// Run the UCI loop on stdin until `quit` or end of input.
pub fn run(hash: usize, threads: usize) {
    let mut uci = Uci::new(hash, threads);
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let args: Vec<&str> = line.split_whitespace().collect();
        match args.first().copied() {
            Some("uci") => {
                println!("id name chess-rs {}", env!("CARGO_PKG_VERSION"));
                println!("id author the chess-rs authors");
                println!("option name Hash type spin default {} min 1 max {MAX_HASH}", uci.hash);
                println!("option name Threads type spin default {} min 1 max {MAX_THREADS}", uci.threads);
                println!("option name Clear Hash type button");
                println!("uciok");
            }
            Some("isready") => println!("readyok"),
            Some("setoption") => uci.set_option(&args[1..]),
            Some("ucinewgame") => {
                uci.stop();
                uci.engine.lock().unwrap().clear();
            }
            Some("position") => {
                uci.stop();
                if let Err(e) = uci.set_position(&args[1..]) {
                    println!("info string error: {e}");
                }
            }
            Some("go") => uci.go(&args[1..]),
            Some("stop") => uci.stop(),
            Some("ponderhit") => uci.stop.store(true, Ordering::Relaxed),
            Some("quit") => break,
            Some("d") => println!("{}", uci.pos.to_fen()),
            _ => {}
        }
    }
    uci.stop();
}
