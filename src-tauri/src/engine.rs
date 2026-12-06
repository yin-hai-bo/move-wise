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

    fn wait_for<T>(&self, timeout: Duration, parse: impl Fn(&str) -> Option<T>) -> Result<T, String> {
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

pub fn search(path: &Path, moves: &[String], difficulty: Difficulty, control: &Arc<SearchControl>) -> Result<String, String> {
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
    let (depth, nodes, milliseconds) = difficulty.limits();
    engine.send(&format!("go depth {depth} nodes {nodes} movetime {milliseconds}"))?;
    let movement = engine.wait_for(Duration::from_millis(milliseconds + 5000), |line| {
        let mut words = line.split_whitespace();
        (words.next() == Some("bestmove")).then(|| words.next().unwrap_or("").to_owned())
    })?;
    let bytes = movement.as_bytes();
    if bytes.len() != 4
        || ![0, 2].iter().all(|&index| (b'a'..=b'i').contains(&bytes[index]))
        || ![1, 3].iter().all(|&index| bytes[index].is_ascii_digit())
    {
        return Err("对弈引擎未返回有效着法，请重试。".into());
    }
    Ok(movement)
}

#[cfg(test)]
mod tests {
    use super::*;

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
