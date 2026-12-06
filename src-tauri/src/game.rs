use crate::engine::{self, Difficulty, Evaluation, Score, SearchControl};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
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

pub struct SearchRequest {
    engine_path: PathBuf,
    game: GameSnapshot,
    difficulty: Difficulty,
    cancelled: Arc<SearchControl>,
}

impl SearchRequest {
    pub fn run(&self) -> Result<String, String> {
        engine::search(&self.engine_path, &self.game.moves, self.difficulty, &self.cancelled)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct AnalysisStep {
    movement: String,
    fen: String,
    in_check: bool,
    result: GameResult,
}

#[derive(Clone, Debug, Serialize)]
pub struct PositionAnalysis {
    #[serde(flatten)]
    snapshot: GameSnapshot,
    score: Option<Score>,
    depth: u32,
    nodes: u64,
    line: Vec<AnalysisStep>,
}

pub struct AnalysisRequest {
    engine_path: PathBuf,
    game_id: u64,
    control: Arc<SearchControl>,
    positions: Vec<GameSnapshot>,
    cached: Vec<PositionAnalysis>,
}

impl AnalysisRequest {
    pub fn run(&self) -> Result<Vec<Option<Evaluation>>, String> {
        self.positions
            .iter()
            .map(|position| {
                if self.control.is_cancelled() {
                    return Err("分析已取消。".into());
                }
                if position.position.result != GameResult::Ongoing {
                    return Ok(None);
                }
                engine::analyze(&self.engine_path, &position.moves, &self.control).map(Some)
            })
            .collect()
    }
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
    difficulty: Difficulty,
    cancelled: Arc<SearchControl>,
    thinking: bool,
    analysis_control: Arc<SearchControl>,
    analyses: BTreeMap<usize, PositionAnalysis>,
}

impl GameService {
    pub fn new(engine_path: PathBuf) -> Self {
        Self {
            engine_path,
            engine: None,
            current: None,
            next_id: 0,
            difficulty: Difficulty::Beginner,
            cancelled: Arc::new(SearchControl::default()),
            thinking: false,
            analysis_control: Arc::new(SearchControl::default()),
            analyses: BTreeMap::new(),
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

    pub fn new_game(&mut self, player_side: Side, difficulty: Difficulty) -> Result<GameSnapshot, String> {
        self.shutdown();
        self.cancelled = Arc::new(SearchControl::default());
        self.difficulty = difficulty;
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
        self.apply_move(movement)
    }

    fn apply_move(&mut self, movement: String) -> Result<GameSnapshot, String> {
        let current = self.current.as_ref().ok_or("请先开始新局。")?;
        let mut moves = current.moves.clone();
        let player_side = current.player_side;
        let game_id = current.game_id;
        moves.push(movement);
        let position = self.query(&moves)?;
        self.analysis_control.cancel();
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

    pub fn prepare_search(&mut self, game_id: u64, revision: usize) -> Result<SearchRequest, String> {
        let current = self.current.as_ref().ok_or("请先开始新局。")?;
        if current.game_id != game_id || current.revision != revision {
            return Err("棋局已变化，请使用当前局面重试。".into());
        }
        if current.position.result != GameResult::Ongoing || current.position.turn == current.player_side {
            return Err("当前无需引擎走棋。".into());
        }
        if self.thinking {
            return Err("引擎正在思考，请稍候。".into());
        }
        self.thinking = true;
        Ok(SearchRequest {
            engine_path: self.engine_path.clone(),
            game: current.clone(),
            difficulty: self.difficulty,
            cancelled: Arc::clone(&self.cancelled),
        })
    }

    pub fn finish_search(&mut self, request: SearchRequest, result: Result<String, String>) -> Result<GameSnapshot, String> {
        let current = self.current.as_ref().ok_or("棋局已结束。")?;
        if request.cancelled.is_cancelled() || current.game_id != request.game.game_id || current.revision != request.game.revision {
            return Err("棋局已变化，搜索结果已丢弃。".into());
        }
        self.thinking = false;
        let movement = result?;
        if !current.position.legal_moves.contains(&movement) {
            return Err("引擎返回了不合法着法，请重试。".into());
        }
        self.apply_move(movement)
    }

    pub fn end_game(&mut self, game_id: u64) {
        if self.current.as_ref().is_some_and(|game| game.game_id == game_id) {
            self.shutdown();
        }
    }

    pub fn prepare_analysis(&mut self, game_id: u64, revision: usize) -> Result<AnalysisRequest, String> {
        let current = self.current.as_ref().ok_or("请先开始新局。")?.clone();
        if current.game_id != game_id || revision > current.revision {
            return Err("分析局面与当前棋局不匹配。".into());
        }
        self.analysis_control.cancel();
        self.analysis_control = Arc::new(SearchControl::default());
        let mut positions = Vec::new();
        let mut cached = Vec::new();
        // Include the two preceding plies so both players' moves can be compared.
        for ply in revision.saturating_sub(2)..=revision {
            if let Some(analysis) = self.analyses.get(&ply) {
                cached.push(analysis.clone());
            } else {
                let moves = current.moves[..ply].to_vec();
                let position = self.query(&moves)?;
                positions.push(GameSnapshot {
                    game_id,
                    revision: ply,
                    player_side: current.player_side,
                    moves,
                    position,
                });
            }
        }
        Ok(AnalysisRequest {
            engine_path: self.engine_path.clone(),
            game_id,
            control: Arc::clone(&self.analysis_control),
            positions,
            cached,
        })
    }

    pub fn finish_analysis(
        &mut self,
        request: AnalysisRequest,
        evaluations: Result<Vec<Option<Evaluation>>, String>,
    ) -> Result<Vec<PositionAnalysis>, String> {
        if request.control.is_cancelled()
            || !Arc::ptr_eq(&request.control, &self.analysis_control)
            || self.current.as_ref().is_none_or(|current| current.game_id != request.game_id)
        {
            return Err("棋局已变化，分析结果已丢弃。".into());
        }
        let evaluations = evaluations?;
        if evaluations.len() != request.positions.len() {
            return Err("分析结果不完整。".into());
        }
        let mut results = request.cached;
        for (snapshot, evaluation) in request.positions.into_iter().zip(evaluations) {
            let mut line = Vec::new();
            let (score, depth, nodes) = if let Some(evaluation) = evaluation {
                let score = if snapshot.position.turn == snapshot.player_side {
                    evaluation.score
                } else {
                    evaluation.score.reversed()
                };
                let mut moves = snapshot.moves.clone();
                let mut position = snapshot.position.clone();
                for movement in evaluation.pv.into_iter().take(5) {
                    if position.result != GameResult::Ongoing {
                        break;
                    }
                    if !position.legal_moves.contains(&movement) {
                        if line.is_empty() {
                            return Err("引擎分析的首着不合法。".into());
                        }
                        break;
                    }
                    moves.push(movement.clone());
                    position = self.query(&moves)?;
                    line.push(AnalysisStep {
                        movement,
                        fen: position.fen.clone(),
                        in_check: position.in_check,
                        result: position.result.clone(),
                    });
                }
                if line.is_empty() {
                    return Err("引擎分析没有可用的变化线。".into());
                }
                (Some(score), evaluation.depth, evaluation.nodes)
            } else {
                if snapshot.position.result == GameResult::Ongoing {
                    return Err("引擎未返回评分。".into());
                }
                ((snapshot.position.result == GameResult::Draw).then_some(Score::Cp(0)), 0, 0)
            };
            results.push(PositionAnalysis {
                snapshot,
                score,
                depth,
                nodes,
                line,
            });
        }
        for analysis in &results {
            self.analyses.insert(analysis.snapshot.revision, analysis.clone());
        }
        results.sort_by_key(|analysis| analysis.snapshot.revision);
        Ok(results)
    }

    pub fn shutdown(&mut self) {
        self.cancelled.cancel();
        self.analysis_control.cancel();
        self.analyses.clear();
        self.current = None;
        self.thinking = false;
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
        assert!(service.new_game(Side::Red, Difficulty::Beginner).is_err());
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
        let start = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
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
        let old = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        let black = service.new_game(Side::Black, Difficulty::Beginner).unwrap();
        assert!(service.make_move(old.game_id, 0, "b0a2".into()).is_err());
        assert!(service.make_move(black.game_id, 0, "b0a2".into()).is_err());
        let red = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        assert!(service.make_move(red.game_id, 1, "b0a2".into()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn engine_is_reaped_on_shutdown_and_recreated_on_demand() {
        let mut service = service();
        service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        service.shutdown();
        assert!(service.engine.is_none());
        assert_eq!(
            service
                .new_game(Side::Red, Difficulty::Beginner)
                .unwrap()
                .position
                .legal_moves
                .len(),
            44
        );
    }

    #[cfg(windows)]
    #[test]
    fn failed_engine_does_not_commit_a_move_and_can_recover() {
        let mut service = service();
        let start = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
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

    #[cfg(windows)]
    #[test]
    fn engine_moves_are_validated_and_failed_searches_can_retry() {
        let mut service = service();
        let start = service.new_game(Side::Black, Difficulty::Beginner).unwrap();
        let request = service.prepare_search(start.game_id, 0).unwrap();
        assert!(service.prepare_search(start.game_id, 0).is_err());
        assert!(service.finish_search(request, Err("search failed".into())).is_err());
        assert_eq!(service.current.as_ref().unwrap().revision, 0);
        let request = service.prepare_search(start.game_id, 0).unwrap();
        assert!(service.finish_search(request, Ok("a0a9".into())).is_err());
        assert_eq!(service.current.as_ref().unwrap().revision, 0);
        let request = service.prepare_search(start.game_id, 0).unwrap();
        let next = service.finish_search(request, Ok("b0a2".into())).unwrap();
        assert_eq!(next.revision, 1);
        assert_eq!(next.position.turn, Side::Black);
        assert!(service.prepare_search(next.game_id, next.revision).is_err());
        assert_eq!(service.make_move(next.game_id, next.revision, "b9a7".into()).unwrap().revision, 2);
    }

    #[cfg(windows)]
    #[test]
    fn leaving_or_replacing_a_game_discards_its_search() {
        let mut service = service();
        let old = service.new_game(Side::Black, Difficulty::Beginner).unwrap();
        let request = service.prepare_search(old.game_id, 0).unwrap();
        let new = service.new_game(Side::Black, Difficulty::Challenge).unwrap();
        let new_request = service.prepare_search(new.game_id, 0).unwrap();
        assert!(request.cancelled.is_cancelled());
        assert!(service.finish_search(request, Ok("b0a2".into())).is_err());
        assert!(service.thinking, "old response must not clear a new game's search");
        service.end_game(old.game_id);
        assert!(service.current.is_some(), "late page cleanup must not close a new game");
        service.end_game(new.game_id);
        assert!(new_request.cancelled.is_cancelled());
        assert!(service.finish_search(new_request, Ok("b0a2".into())).is_err());
        assert!(service.current.is_none());
    }

    #[cfg(windows)]
    #[test]
    fn history_adjudication_ends_the_game_and_prevents_more_searches() {
        let mut service = service();
        let mut state = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        for (human, engine) in [("b0a2", "b9a7"), ("a2b0", "a7b9"), ("b0a2", "b9a7"), ("a2b0", "a7b9")] {
            state = service.make_move(state.game_id, state.revision, human.into()).unwrap();
            let request = service.prepare_search(state.game_id, state.revision).unwrap();
            state = service.finish_search(request, Ok(engine.into())).unwrap();
        }
        assert_eq!(state.position.result, GameResult::Draw);
        assert!(state.position.legal_moves.is_empty());
        assert!(service.prepare_search(state.game_id, state.revision).is_err());
        assert!(service.make_move(state.game_id, state.revision, "b0a2".into()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn real_uci_engine_replies_for_both_sides_at_every_difficulty() {
        for difficulty in [Difficulty::Beginner, Difficulty::Intermediate, Difficulty::Challenge] {
            for side in [Side::Red, Side::Black] {
                let mut service = service();
                let mut state = service.new_game(side, difficulty).unwrap();
                for _ in 0..2 {
                    if state.position.turn == side {
                        let movement = state.position.legal_moves[0].clone();
                        state = service.make_move(state.game_id, state.revision, movement).unwrap();
                    }
                    let request = service.prepare_search(state.game_id, state.revision).unwrap();
                    let movement = request.run().unwrap();
                    assert!(state.position.legal_moves.contains(&movement));
                    let revision = state.revision;
                    state = service.finish_search(request, Ok(movement)).unwrap();
                    assert_eq!(state.revision, revision + 1);
                    assert_eq!(state.position.turn, side);
                }
                service.end_game(state.game_id);
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn real_analysis_normalizes_scores_validates_lines_and_reuses_cache() {
        for side in [Side::Red, Side::Black] {
            let mut service = service();
            let state = service.new_game(side, Difficulty::Beginner).unwrap();
            let request = service.prepare_analysis(state.game_id, 0).unwrap();
            let evaluations = request.run().unwrap();
            let raw = evaluations[0].as_ref().unwrap();
            let expected = if side == Side::Red {
                raw.score.clone()
            } else {
                raw.score.reversed()
            };
            let results = service.finish_analysis(request, Ok(evaluations)).unwrap();
            assert_eq!(results[0].score, Some(expected));
            assert!(results[0].depth > 0);
            assert!(!results[0].line.is_empty());
            let mut moves = Vec::new();
            for step in &results[0].line {
                let before = service.query(&moves).unwrap();
                assert!(before.legal_moves.contains(&step.movement));
                moves.push(step.movement.clone());
                assert_eq!(service.query(&moves).unwrap().fen, step.fen);
            }
            assert_eq!(service.current.as_ref().unwrap().revision, 0);
            let cached = service.prepare_analysis(state.game_id, 0).unwrap();
            assert!(cached.positions.is_empty());
            assert_eq!(service.finish_analysis(cached, Ok(vec![])).unwrap().len(), 1);
            if side == Side::Red {
                service.make_move(state.game_id, 0, "h2e2".into()).unwrap();
                let request = service.prepare_search(state.game_id, 1).unwrap();
                service.finish_search(request, Ok("h9g7".into())).unwrap();
            } else {
                let request = service.prepare_search(state.game_id, 0).unwrap();
                service.finish_search(request, Ok("h2e2".into())).unwrap();
                service.make_move(state.game_id, 1, "h9g7".into()).unwrap();
            }
            let request = service.prepare_analysis(state.game_id, 2).unwrap();
            assert_eq!(request.positions.len(), 2);
            let evaluations = request.run().unwrap();
            let expected: Vec<_> = request
                .positions
                .iter()
                .zip(&evaluations)
                .map(|(position, evaluation)| {
                    let score = &evaluation.as_ref().unwrap().score;
                    if position.position.turn == side {
                        score.clone()
                    } else {
                        score.reversed()
                    }
                })
                .collect();
            let results = service.finish_analysis(request, Ok(evaluations)).unwrap();
            assert_eq!(results.len(), 3);
            assert_eq!(results[1].score.as_ref(), Some(&expected[0]));
            assert_eq!(results[2].score.as_ref(), Some(&expected[1]));
            assert_eq!(service.current.as_ref().unwrap().revision, 2);
        }
    }

    #[cfg(windows)]
    #[test]
    fn moving_leaving_and_new_analysis_requests_cancel_old_analysis() {
        let mut service = service();
        let state = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        let old = service.prepare_analysis(state.game_id, 0).unwrap();
        let fresh = service.prepare_analysis(state.game_id, 0).unwrap();
        assert!(old.control.is_cancelled());
        assert!(service.finish_analysis(old, Ok(vec![])).is_err());
        std::thread::scope(|scope| {
            let running = scope.spawn(|| fresh.run());
            std::thread::sleep(Duration::from_millis(50));
            service.make_move(state.game_id, 0, "b0a2".into()).unwrap();
            assert!(fresh.control.is_cancelled());
            assert!(running.join().unwrap().is_err());
        });
        assert!(service.finish_analysis(fresh, Ok(vec![])).is_err());
        let request = service.prepare_analysis(state.game_id, 1).unwrap();
        service.end_game(state.game_id);
        assert!(request.control.is_cancelled());
        assert!(service.finish_analysis(request, Ok(vec![])).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn terminal_analysis_needs_no_search_and_invalid_pv_is_not_published() {
        let mut service = service();
        let state = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        let request = service.prepare_analysis(state.game_id, 0).unwrap();
        let invalid = Evaluation {
            depth: 1,
            nodes: 1,
            score: Score::Cp(10),
            pv: vec!["a0a9".into()],
        };
        assert!(service.finish_analysis(request, Ok(vec![Some(invalid)])).is_err());
        assert!(service.analyses.is_empty());
        let moves = "b0a2 b9a7 a2b0 a7b9 b0a2 b9a7 a2b0 a7b9"
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let position = service.query(&moves).unwrap();
        service.current = Some(GameSnapshot {
            game_id: state.game_id,
            revision: moves.len(),
            player_side: Side::Red,
            moves,
            position,
        });
        let mut request = service.prepare_analysis(state.game_id, 8).unwrap();
        request.positions.retain(|position| position.revision == 8);
        request.engine_path = PathBuf::from("no-engine-needed.exe");
        let evaluations = request.run().unwrap();
        assert!(evaluations[0].is_none());
        let result = service.finish_analysis(request, Ok(evaluations)).unwrap();
        assert_eq!(result[0].snapshot.position.result, GameResult::Draw);
        assert_eq!(result[0].score, Some(Score::Cp(0)));
        assert!(result[0].line.is_empty());
    }
}
