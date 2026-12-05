use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::Duration,
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Red,
    Black,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GameResult {
    Ongoing,
    RedWin,
    BlackWin,
    Draw,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Position {
    fen: String,
    turn: Side,
    in_check: bool,
    result: GameResult,
    reason: String,
    applied_moves: usize,
    legal_moves: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct GameSnapshot {
    game_id: u64,
    revision: usize,
    player_side: Side,
    moves: Vec<String>,
    #[serde(flatten)]
    position: Position,
}

struct RulesProcess {
    child: Child,
    stdin: ChildStdin,
    replies: Receiver<Result<String, String>>,
}

impl RulesProcess {
    fn start(path: &PathBuf) -> Result<Self, String> {
        let mut command = Command::new(path);
        command
            .args(["--rules"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = command.spawn().map_err(|error| format!("无法启动皮卡鱼规则引擎：{error}"))?;
        let stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        let (sender, replies) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if sender.send(line.map_err(|error| error.to_string())).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, stdin, replies })
    }

    fn query(&mut self, moves: &[String]) -> Result<Position, String> {
        let request = if moves.is_empty() {
            "position startpos".to_owned()
        } else {
            format!("position startpos moves {}", moves.join(" "))
        };
        writeln!(self.stdin, "{request}")
            .and_then(|()| self.stdin.flush())
            .map_err(|error| format!("规则引擎通信失败：{error}"))?;
        let line = self
            .replies
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| "规则引擎未及时响应，请返回首页后重试。".to_owned())??;
        parse_reply(&line, moves.len())
    }
}

impl Drop for RulesProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn parse_reply(line: &str, expected_moves: usize) -> Result<Position, String> {
    let reply: serde_json::Value = serde_json::from_str(line).map_err(|_| "规则引擎返回了无效数据。".to_owned())?;
    if reply["version"] != 1 {
        return Err("规则引擎协议版本不匹配。".to_owned());
    }
    match reply["ok"].as_bool() {
        Some(false) => return Err(format!("着法未被接受：{}", reply["message"].as_str().unwrap_or("未知错误"))),
        Some(true) => {}
        None => return Err("规则引擎返回了无效数据。".to_owned()),
    }
    let position: Position = serde_json::from_value(reply).map_err(|_| "规则引擎局面数据不完整。".to_owned())?;
    if position.applied_moves != expected_moves {
        return Err("规则引擎与当前棋局不同步。".to_owned());
    }
    Ok(position)
}

pub struct GameService {
    engine_path: PathBuf,
    engine: Option<RulesProcess>,
    current: Option<GameSnapshot>,
    next_id: u64,
}

impl GameService {
    pub fn new(engine_path: PathBuf) -> Self {
        Self {
            engine_path,
            engine: None,
            current: None,
            next_id: 0,
        }
    }

    fn query(&mut self, moves: &[String]) -> Result<Position, String> {
        if self.engine.is_none() {
            self.engine = Some(RulesProcess::start(&self.engine_path)?);
        }
        let result = self.engine.as_mut().expect("engine initialized").query(moves);
        if result.is_err() {
            // Discard a timed-out process so a late reply cannot affect the next request.
            self.engine = None;
        }
        result
    }

    pub fn new_game(&mut self, player_side: Side) -> Result<GameSnapshot, String> {
        let position = self.query(&[])?;
        self.next_id += 1;
        let snapshot = GameSnapshot {
            game_id: self.next_id,
            revision: 0,
            player_side,
            moves: vec![],
            position,
        };
        self.current = Some(snapshot.clone());
        Ok(snapshot)
    }

    pub fn make_move(&mut self, game_id: u64, revision: usize, movement: String) -> Result<GameSnapshot, String> {
        let current = self.current.as_ref().ok_or("请先开始新局。")?;
        if current.game_id != game_id || current.revision != revision {
            return Err("棋局已变化，请使用当前局面重试。".to_owned());
        }
        if current.position.result != GameResult::Ongoing {
            return Err("本局已经结束。".to_owned());
        }
        if current.player_side != current.position.turn {
            return Err("尚未轮到你走棋。".to_owned());
        }
        if !current.position.legal_moves.contains(&movement) {
            return Err("这一步不合法，请选择高亮的落点。".to_owned());
        }
        let mut moves = current.moves.clone();
        let player_side = current.player_side;
        moves.push(movement);
        let position = self.query(&moves)?;
        let snapshot = GameSnapshot {
            game_id,
            revision: moves.len(),
            player_side,
            moves,
            position,
        };
        self.current = Some(snapshot.clone());
        Ok(snapshot)
    }

    pub fn shutdown(&mut self) {
        self.engine = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_and_mismatched_protocol_replies() {
        assert!(parse_reply("not json", 0).is_err());
        assert!(parse_reply(r#"{"version":2,"ok":true}"#, 0).is_err());
        assert!(parse_reply(r#"{"version":1,"ok":false,"message":"Illegal move"}"#, 0).is_err());
        assert!(parse_reply(r#"{"version":1,"ok":true}"#, 0).is_err());
        assert!(parse_reply(r#"{"version":1,"ok":true,"fen":"test","turn":"red","in_check":false,"result":"ongoing","reason":"none","applied_moves":1,"legal_moves":[]}"#, 0).is_err());
    }

    #[test]
    fn missing_engine_is_reported() {
        let mut service = GameService::new(PathBuf::from("missing-pikafish.exe"));
        assert!(service.new_game(Side::Red).is_err());
        assert!(service.current.is_none());
    }

    #[cfg(windows)]
    fn service() -> GameService {
        GameService::new(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/pikafish/pikafish.exe"))
    }

    #[cfg(windows)]
    #[test]
    fn real_engine_checks_moves_and_keeps_authoritative_state() {
        let mut service = service();
        let start = service.new_game(Side::Red).unwrap();
        assert_eq!(start.position.legal_moves.len(), 44);
        assert!(service.make_move(start.game_id, 0, "b0d1".into()).is_err());
        assert_eq!(service.current.as_ref().unwrap().revision, 0);
        let next = service.make_move(start.game_id, 0, "b0a2".into()).unwrap();
        assert_eq!(next.position.turn, Side::Black);
        assert_eq!(next.moves, ["b0a2"]);
        assert_eq!(next.revision, 1);
        assert!(service.make_move(next.game_id, 1, "b9a7".into()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn stale_games_and_wrong_turns_are_rejected() {
        let mut service = service();
        let old = service.new_game(Side::Red).unwrap();
        let black = service.new_game(Side::Black).unwrap();
        assert!(service.make_move(old.game_id, 0, "b0a2".into()).is_err());
        assert!(service.make_move(black.game_id, 0, "b0a2".into()).is_err());
        let red = service.new_game(Side::Red).unwrap();
        assert!(service.make_move(red.game_id, 1, "b0a2".into()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn engine_is_reaped_on_shutdown_and_recreated_on_demand() {
        let mut service = service();
        service.new_game(Side::Red).unwrap();
        service.shutdown();
        assert!(service.engine.is_none());
        assert_eq!(service.new_game(Side::Red).unwrap().position.legal_moves.len(), 44);
    }

    #[cfg(windows)]
    #[test]
    fn failed_engine_does_not_commit_a_move_and_can_recover() {
        let mut service = service();
        let start = service.new_game(Side::Red).unwrap();
        let engine = service.engine.as_mut().unwrap();
        engine.child.kill().unwrap();
        engine.child.wait().unwrap();
        assert!(service.make_move(start.game_id, 0, "b0a2".into()).is_err());
        assert_eq!(service.current.as_ref().unwrap().revision, 0);
        assert!(service.engine.is_none());
        assert_eq!(service.make_move(start.game_id, 0, "b0a2".into()).unwrap().revision, 1);
    }

    #[cfg(windows)]
    #[test]
    fn stalled_reply_times_out() {
        use std::os::windows::process::CommandExt;

        let path = service().engine_path;
        let mut child = Command::new(path)
            .arg("--rules")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .creation_flags(0x08000000)
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let (_sender, replies) = mpsc::channel();
        let mut process = RulesProcess { child, stdin, replies };
        assert!(process.query(&[]).unwrap_err().contains("未及时响应"));
    }
}
