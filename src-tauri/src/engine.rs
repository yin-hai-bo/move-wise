use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum Difficulty {
    #[serde(rename = "入门")]
    Beginner,
    #[serde(rename = "进阶")]
    Intermediate,
    #[serde(rename = "挑战")]
    Challenge,
}

impl Difficulty {
    fn limits(self) -> (u32, u32, u64) {
        match self {
            Self::Beginner => (1, 500, 200),
            Self::Intermediate => (5, 12_000, 600),
            Self::Challenge => (12, 150_000, 1800),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Score {
    Cp(i32),
    Mate(i32),
}

impl Score {
    pub fn reversed(&self) -> Self {
        match self {
            Self::Cp(value) => Self::Cp(value.saturating_neg()),
            Self::Mate(value) => Self::Mate(value.saturating_neg()),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Evaluation {
    pub depth: u32,
    pub nodes: u64,
    pub score: Score,
    pub pv: Vec<String>,
}

fn valid_move(movement: &str) -> bool {
    let bytes = movement.as_bytes();
    bytes.len() == 4
        && [0, 2].iter().all(|&index| (b'a'..=b'i').contains(&bytes[index]))
        && [1, 3].iter().all(|&index| bytes[index].is_ascii_digit())
}

fn parse_info(line: &str) -> Option<Evaluation> {
    let words: Vec<_> = line.split_whitespace().collect();
    if words.first() != Some(&"info") || words.contains(&"string") || words.contains(&"lowerbound") || words.contains(&"upperbound") {
        return None;
    }
    let field = |name: &str| words.windows(2).find(|pair| pair[0] == name).map(|pair| pair[1]);
    if field("multipv").is_some_and(|value| value != "1") {
        return None;
    }
    let index = words.iter().position(|word| *word == "score")?;
    let value = words.get(index + 2)?.parse().ok()?;
    let score = match *words.get(index + 1)? {
        "cp" => Score::Cp(value),
        "mate" => Score::Mate(value),
        _ => return None,
    };
    let pv: Vec<String> = words[words.iter().position(|word| *word == "pv")? + 1..]
        .iter()
        .map(|word| word.to_string())
        .collect();
    if pv.is_empty() || !pv.iter().all(|movement| valid_move(movement)) {
        return None;
    }
    Some(Evaluation {
        depth: field("depth")?.parse().ok()?,
        nodes: field("nodes")?.parse().ok()?,
        score,
        pv,
    })
}

#[derive(Default)]
pub struct SearchControl {
    cancelled: AtomicBool,
    child: Mutex<Option<Child>>,
}

impl SearchControl {
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.reap();
    }

    fn reap(&self) {
        if let Some(mut child) = self.child.lock().unwrap_or_else(|error| error.into_inner()).take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

struct UciProcess {
    control: Arc<SearchControl>,
    stdin: ChildStdin,
    replies: Receiver<Result<String, std::io::Error>>,
}

impl UciProcess {
    fn start(path: &Path, control: &Arc<SearchControl>) -> Result<Self, String> {
        let mut running = control.child.lock().map_err(|_| "引擎进程状态不可用。")?;
        if control.is_cancelled() {
            return Err("搜索已取消。".into());
        }
        let mut command = Command::new(path);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn().map_err(|error| format!("无法启动皮卡鱼对弈引擎：{error}"))?;
        let stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        *running = Some(child);
        let (sender, replies) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            control: Arc::clone(control),
            stdin,
            replies,
        })
    }

    fn send(&mut self, command: &str) -> Result<(), String> {
        writeln!(self.stdin, "{command}")
            .and_then(|()| self.stdin.flush())
            .map_err(|error| format!("对弈引擎通信失败：{error}"))
    }

    fn wait_for<T>(&self, timeout: Duration, mut parse: impl FnMut(&str) -> Option<T>) -> Result<T, String> {
        let deadline = Instant::now() + timeout;
        loop {
            if self.control.is_cancelled() {
                return Err("搜索已取消。".into());
            }
            if Instant::now() >= deadline {
                return Err("对弈引擎响应超时，请重试。".into());
            }
            match self.replies.recv_timeout(Duration::from_millis(25)) {
                Ok(Ok(line)) => {
                    if let Some(result) = parse(&line) {
                        return Ok(result);
                    }
                }
                Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(if self.control.is_cancelled() {
                        "搜索已取消。"
                    } else {
                        "对弈引擎已断开，请检查 NNUE 权重后重试。"
                    }
                    .into());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

impl Drop for UciProcess {
    fn drop(&mut self) {
        self.control.reap();
    }
}

fn run_search(
    path: &Path,
    moves: &[String],
    limits: (u32, u32, u64),
    control: &Arc<SearchControl>,
) -> Result<(String, Option<Evaluation>), String> {
    if control.is_cancelled() {
        return Err("搜索已取消。".into());
    }
    let network = path.with_file_name("pikafish.nnue");
    if !network.is_file() {
        return Err("缺少 NNUE 权重，请先执行 pnpm engine:prepare。".into());
    }
    let mut engine = UciProcess::start(path, control)?;
    engine.send("uci")?;
    engine.wait_for(Duration::from_secs(10), |line| (line == "uciok").then_some(()))?;
    engine.send("setoption name Threads value 1")?;
    engine.send("setoption name Hash value 32")?;
    engine.send(&format!("setoption name EvalFile value {}", network.display()))?;
    engine.send("ucinewgame")?;
    engine.send("isready")?;
    engine.wait_for(Duration::from_secs(10), |line| (line == "readyok").then_some(()))?;
    engine.send(&format!("position startpos moves {}", moves.join(" ")))?;
    let (depth, nodes, milliseconds) = limits;
    engine.send(&format!("go depth {depth} nodes {nodes} movetime {milliseconds}"))?;
    let mut evaluation = None;
    let movement = engine.wait_for(Duration::from_millis(milliseconds + 5000), |line| {
        if let Some(info) = parse_info(line) {
            evaluation = Some(info);
        }
        let mut words = line.split_whitespace();
        (words.next() == Some("bestmove")).then(|| words.next().unwrap_or("").to_owned())
    })?;
    if !valid_move(&movement) {
        return Err("对弈引擎未返回有效着法，请重试。".into());
    }
    Ok((movement, evaluation))
}

pub fn search(path: &Path, moves: &[String], difficulty: Difficulty, control: &Arc<SearchControl>) -> Result<String, String> {
    run_search(path, moves, difficulty.limits(), control).map(|(movement, _)| movement)
}

pub fn analyze(path: &Path, moves: &[String], control: &Arc<SearchControl>) -> Result<Evaluation, String> {
    let (movement, evaluation) = run_search(path, moves, (18, 500_000, 1000), control)?;
    evaluation
        .filter(|info| info.pv.first() == Some(&movement))
        .ok_or_else(|| "引擎未返回一致的评分与变化线，请重新分析。".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_primary_scores_and_variations_only() {
        let cp = parse_info("info depth 12 seldepth 18 multipv 1 score cp -43 nodes 12345 time 100 pv h2e2 h9g7").unwrap();
        assert_eq!(cp.score, Score::Cp(-43));
        assert_eq!(cp.depth, 12);
        assert_eq!(cp.nodes, 12345);
        assert_eq!(cp.pv, ["h2e2", "h9g7"]);
        assert_eq!(
            parse_info("info depth 5 score mate -3 nodes 99 pv a0a1").unwrap().score,
            Score::Mate(-3)
        );
        for line in [
            "info string score cp 1 pv a0a1",
            "info depth 8 multipv 2 score cp 10 nodes 1 pv a0a1",
            "info depth 8 score cp 10 lowerbound nodes 1 pv a0a1",
            "info depth 8 score cp 10 upperbound nodes 1 pv a0a1",
            "info depth 8 score cp bad nodes 1 pv a0a1",
            "info depth 8 score cp 10 nodes 1",
            "info depth 8 score cp 10 nodes 1 pv 0000",
        ] {
            assert!(parse_info(line).is_none(), "{line}");
        }
        assert_eq!(Score::Cp(45).reversed(), Score::Cp(-45));
        assert_eq!(Score::Mate(-3).reversed(), Score::Mate(3));
    }

    #[test]
    fn difficulty_budgets_increase() {
        let easy = Difficulty::Beginner.limits();
        let medium = Difficulty::Intermediate.limits();
        let hard = Difficulty::Challenge.limits();
        assert!(easy.0 < medium.0 && medium.0 < hard.0);
        assert!(easy.1 < medium.1 && medium.1 < hard.1);
        assert!(easy.2 < medium.2 && medium.2 < hard.2);
        assert!(serde_json::from_str::<Difficulty>("\"invalid\"").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn cancellation_interrupts_a_wait_and_reaps_the_process() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/pikafish/pikafish.exe");
        let control = Arc::new(SearchControl::default());
        let engine = UciProcess::start(&path, &control).unwrap();
        let waiter = std::thread::spawn(move || engine.wait_for(Duration::from_secs(10), |_| None::<()>));
        let started = Instant::now();
        control.cancel();
        assert!(control.child.lock().unwrap().is_none());
        assert!(waiter.join().unwrap().unwrap_err().contains("取消"));
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
