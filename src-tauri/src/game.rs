use crate::engine::{self, Difficulty, Evaluation, Score, SearchControl};
use crate::{
    pgn::{self, Record, SavedAnalysis},
    saves,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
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

    pub fn candidates(&self) -> Result<Vec<Evaluation>, String> {
        engine::reply_candidates(
            &self.engine_path,
            &self.game.moves,
            self.difficulty,
            self.game.position.legal_moves.len(),
            &self.cancelled,
        )
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ReplyCandidate {
    movement: String,
    score: Score,
    depth: u32,
    nodes: u64,
    fen: String,
    in_check: bool,
    result: GameResult,
}

#[derive(Clone, Debug, Serialize)]
pub struct EngineReplies {
    game_id: u64,
    revision: usize,
    choices: Vec<ReplyCandidate>,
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

fn red_or_player(score: &Option<Score>, side: Side) -> Option<Score> {
    match side {
        Side::Red => score.clone(),
        Side::Black => score.as_ref().map(Score::reversed),
    }
}

pub struct AnalysisRequest {
    deep: bool,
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
                engine::analyze(&self.engine_path, &position.moves, &self.control, self.deep).map(Some)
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

fn today() -> String {
    chrono::Local::now().format("%Y.%m.%d").to_string()
}
#[derive(Serialize)]
pub struct SaveStatus {
    dirty: bool,
    name: Option<String>,
}
#[derive(Serialize)]
pub struct Loaded {
    history: Vec<GameSnapshot>,
    analyses: Vec<PositionAnalysis>,
    name: String,
    difficulty: Option<Difficulty>,
    review: bool,
    unknown: bool,
    linked: bool,
}

pub struct GameService {
    saved: Option<(PathBuf, Record)>,
    date: String,
    review: bool,
    engine_path: PathBuf,
    engine: Option<RulesProcess>,
    current: Option<GameSnapshot>,
    next_id: u64,
    difficulty: Difficulty,
    cancelled: Arc<SearchControl>,
    thinking: bool,
    analysis_control: Arc<SearchControl>,
    analyses: BTreeMap<usize, PositionAnalysis>,
    loaded_through: Option<usize>,
    replies: Option<EngineReplies>,
}

impl GameService {
    pub fn new(engine_path: PathBuf) -> Self {
        Self {
            engine_path,
            saved: None,
            date: today(),
            review: false,
            engine: None,
            current: None,
            next_id: 0,
            difficulty: Difficulty::Beginner,
            cancelled: Arc::new(SearchControl::default()),
            thinking: false,
            analysis_control: Arc::new(SearchControl::default()),
            analyses: BTreeMap::new(),
            loaded_through: None,
            replies: None,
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
        self.saved = None;
        self.date = today();
        self.review = false;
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

    pub fn status(&self) -> SaveStatus {
        let dirty = self.current.as_ref().is_some_and(|g| {
            !self.review
                && !g.moves.is_empty()
                && self.saved.as_ref().is_none_or(|(_, r)| {
                    r.moves != g.moves
                        || r.side != Some(g.player_side)
                        || r.difficulty != Some(self.difficulty)
                        || r.result != g.position.result
                })
        });
        SaveStatus {
            dirty,
            name: self.saved.as_ref().map(|(_, r)| r.name.clone()),
        }
    }

    fn saved_analyses(&self, through: usize) -> BTreeMap<usize, SavedAnalysis> {
        self.analyses
            .range(..=through)
            .map(|(&ply, a)| {
                (
                    ply,
                    SavedAnalysis {
                        score: red_or_player(&a.score, a.snapshot.player_side),
                        depth: a.depth,
                        nodes: a.nodes,
                        pv: a.line.iter().map(|step| step.movement.clone()).collect(),
                    },
                )
            })
            .collect()
    }

    pub fn save_game(&mut self, dir: &Path, id: u64, name: Option<String>) -> Result<SaveStatus, String> {
        let g = self
            .current
            .as_ref()
            .filter(|g| g.game_id == id && !self.review)
            .ok_or("当前棋局不可保存。")?;
        if g.moves.is_empty() {
            return Err("没有可保存的着法。".into());
        }
        let path = if name.is_none() {
            Some(self.saved.as_ref().ok_or("请先输入棋局名称。")?.0.as_path())
        } else {
            None
        };
        let mut r = Record {
            name: name.or_else(|| self.status().name).unwrap_or_default(),
            date: self.date.clone(),
            side: Some(g.player_side),
            difficulty: Some(self.difficulty),
            native: true,
            result: g.position.result.clone(),
            format: "ICCS".into(),
            moves: g.moves.clone(),
            analyses: self.saved_analyses(g.revision),
        };
        let path = saves::write(dir, path, &mut r)?;
        self.saved = Some((path, r));
        Ok(self.status())
    }

    pub fn preview_save(&mut self, path: &Path) -> Result<GameSnapshot, String> {
        self.replay(&saves::read(path)?)?.pop().ok_or_else(|| "棋谱为空。".into())
    }

    pub fn load(&mut self, path: PathBuf) -> Result<Loaded, String> {
        let mut record = saves::read(&path)?;
        let history = self.replay(&record)?;
        let last = history.last().unwrap();
        record.moves = last.moves.clone();
        record.result = last.position.result.clone();
        let saved = record.native.then(|| (path, record.clone()));
        Ok(self.install(record, history, saved))
    }

    fn replay(&mut self, r: &Record) -> Result<Vec<GameSnapshot>, String> {
        let mut g = GameSnapshot {
            game_id: self.next_id + 1,
            revision: 0,
            player_side: r.side.unwrap_or(Side::Red),
            moves: vec![],
            position: self.query(&[])?,
        };
        let mut history = vec![g.clone()];
        for (i, token) in r.moves.iter().enumerate() {
            if g.position.result != GameResult::Ongoing {
                return Err(format!("第 {} 步已超出终局。", i + 1));
            }
            let movement = pgn::resolve(&r.format, token, &g.position.fen, &g.position.legal_moves)
                .ok_or_else(|| format!("第 {} 步无法识别或不合法：{token}", i + 1))?;
            g.moves.push(movement);
            g.position = self.query(&g.moves)?;
            g.revision = i + 1;
            history.push(g.clone());
        }
        if r.result != GameResult::Ongoing {
            let last = history.last_mut().unwrap();
            if last.position.result != GameResult::Ongoing && last.position.result != r.result {
                return Err("棋谱结果与终局不一致。".into());
            }
            last.position.result = r.result.clone();
        }
        Ok(history)
    }

    fn install(&mut self, r: Record, history: Vec<GameSnapshot>, saved: Option<(PathBuf, Record)>) -> Loaded {
        self.shutdown();
        self.next_id += 1;
        self.cancelled = Arc::new(SearchControl::default());
        self.current = history.last().cloned();
        self.loaded_through = self.current.as_ref().map(|g| g.revision);
        for (ply, a) in r.analyses {
            let snapshot = &history[ply];
            let line = self.analysis_line(snapshot, a.pv).unwrap_or_default();
            self.analyses.insert(
                ply,
                PositionAnalysis {
                    snapshot: snapshot.clone(),
                    score: red_or_player(&a.score, snapshot.player_side),
                    depth: a.depth,
                    nodes: a.nodes,
                    line,
                },
            );
        }
        self.saved = saved;
        self.review = !r.native || r.difficulty.is_none();
        self.difficulty = r.difficulty.unwrap_or(Difficulty::Beginner);
        self.date = r.date;
        Loaded {
            history,
            analyses: self.analyses.values().cloned().collect(),
            name: r.name,
            difficulty: r.difficulty,
            review: self.review,
            unknown: r.native && r.difficulty.is_none(),
            linked: self.saved.is_some(),
        }
    }

    pub fn branch(&mut self, id: u64, ply: usize, side: Side, difficulty: Difficulty) -> Result<Loaded, String> {
        let g = self
            .current
            .as_ref()
            .filter(|g| g.game_id == id && ply <= g.revision)
            .ok_or("棋局已改变。")?;
        if ply == g.revision && g.position.result != GameResult::Ongoing {
            return Err("终局不能续弈。".into());
        }
        let resume = self.review && self.saved.is_some() && ply == g.revision;
        let r = Record {
            name: if resume { self.status().name.unwrap() } else { String::new() },
            date: if resume { self.date.clone() } else { today() },
            side: Some(if resume { g.player_side } else { side }),
            difficulty: Some(difficulty),
            native: true,
            result: GameResult::Ongoing,
            format: "ICCS".into(),
            moves: g.moves[..ply].to_vec(),
            analyses: self.saved_analyses(ply),
        };
        let history = self.replay(&r)?;
        if history.last().unwrap().position.result != GameResult::Ongoing {
            return Err("终局不能续弈。".into());
        }
        let saved = if resume { self.saved.take() } else { None };
        Ok(self.install(r, history, saved))
    }

    pub fn make_move(&mut self, game_id: u64, revision: usize, movement: String) -> Result<GameSnapshot, String> {
        if self.review {
            return Err("请先选择续弈设置。".into());
        }
        let current = self.current.as_ref().ok_or("请先开始新局。")?;
        if current.game_id != game_id || current.revision != revision {
            return Err("棋局已变化，请使用当前局面重试。".to_owned());
        }
        if current.position.result != GameResult::Ongoing {
            return Err("本局已经结束。".to_owned());
        }
        if self.thinking {
            return Err("引擎正在思考，请稍候。".into());
        }
        if !current.position.legal_moves.contains(&movement) {
            return Err("这一步不合法，请选择高亮的落点。".to_owned());
        }
        self.apply_move(movement)
    }

    pub fn undo_move(&mut self, game_id: u64, revision: usize) -> Result<GameSnapshot, String> {
        if self.review {
            return Err("请先选择续弈设置。".into());
        }
        let current = self.current.as_ref().ok_or("请先开始新局。")?;
        if current.game_id != game_id || current.revision != revision {
            return Err("棋局已变化，请使用当前局面重试。".into());
        }
        if current.moves.is_empty() {
            return Err("已经回到开局，无法继续悔棋。".into());
        }
        let moves = current.moves[..current.moves.len() - 1].to_vec();
        let player_side = current.player_side;
        let position = self.query(&moves)?;
        self.cancelled.cancel();
        self.cancelled = Arc::new(SearchControl::default());
        self.analysis_control.cancel();
        self.analysis_control = Arc::new(SearchControl::default());
        self.thinking = false;
        self.replies = None;
        // A new identity rejects delayed commands even after the same ply is reached again.
        self.next_id += 1;
        let snapshot = GameSnapshot {
            game_id: self.next_id,
            revision: moves.len(),
            player_side,
            moves,
            position,
        };
        self.loaded_through = self.loaded_through.map(|ply| ply.min(snapshot.revision));
        self.analyses.retain(|ply, analysis| {
            analysis.snapshot.game_id = snapshot.game_id;
            *ply <= snapshot.revision
        });
        self.current = Some(snapshot.clone());
        Ok(snapshot)
    }

    fn apply_move(&mut self, movement: String) -> Result<GameSnapshot, String> {
        let current = self.current.as_ref().ok_or("请先开始新局。")?;
        let mut moves = current.moves.clone();
        let player_side = current.player_side;
        let game_id = current.game_id;
        moves.push(movement);
        let position = self.query(&moves)?;
        self.analysis_control.cancel();
        self.replies = None;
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
        if self.review {
            return Err("请先选择续弈设置。".into());
        }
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
        self.replies = None;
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

    pub fn finish_candidates(&mut self, request: SearchRequest, evaluations: Result<Vec<Evaluation>, String>) -> Result<EngineReplies, String> {
        let current = self.current.as_ref().ok_or("棋局已结束。")?.clone();
        if request.cancelled.is_cancelled() || current.game_id != request.game.game_id || current.revision != request.game.revision {
            return Err("棋局已变化，应手候选已丢弃。".into());
        }
        self.thinking = false;
        let mut choices = Vec::new();
        for evaluation in evaluations?.into_iter().take(3) {
            let movement = evaluation.pv.first().ok_or("引擎未返回有效应手。")?.clone();
            if !current.position.legal_moves.contains(&movement) || choices.iter().any(|choice: &ReplyCandidate| choice.movement == movement) {
                return Err("引擎候选不合法或重复，请重试。".into());
            }
            let mut moves = current.moves.clone();
            moves.push(movement.clone());
            let after = self.query(&moves)?;
            choices.push(ReplyCandidate {
                movement,
                score: evaluation.score.reversed(), // Computer to move, display from the player’s side.
                depth: evaluation.depth,
                nodes: evaluation.nodes,
                fen: after.fen,
                in_check: after.in_check,
                result: after.result,
            });
        }
        if choices.is_empty() {
            return Err("引擎没有返回可选择的应手，请重试。".into());
        }
        let replies = EngineReplies {
            game_id: current.game_id,
            revision: current.revision,
            choices,
        };
        self.replies = Some(replies.clone());
        Ok(replies)
    }

    pub fn choose_reply(&mut self, game_id: u64, revision: usize, movement: String) -> Result<GameSnapshot, String> {
        let current = self.current.as_ref().ok_or("请先开始新局。")?;
        if current.game_id != game_id || current.revision != revision {
            return Err("棋局已变化，请重新获取应手。".into());
        }
        if self.thinking || current.position.result != GameResult::Ongoing || current.position.turn == current.player_side {
            return Err("当前不能选择电脑应手。".into());
        }
        let replies = self.replies.as_ref().ok_or("请先获取电脑的候选应手。")?;
        if replies.game_id != game_id
            || replies.revision != revision
            || !replies.choices.iter().any(|choice| choice.movement == movement)
            || !current.position.legal_moves.contains(&movement)
        {
            return Err("请选择当前列表中的合法应手。".into());
        }
        self.apply_move(movement)
    }

    pub fn prepare_analysis(&mut self, game_id: u64, revision: usize) -> Result<AnalysisRequest, String> {
        self.analysis_request(game_id, revision, None)
    }

    pub fn cancel_analysis(&self, game_id: u64) {
        if self.current.as_ref().is_some_and(|game| game.game_id == game_id) {
            self.analysis_control.cancel();
        }
    }

    // A whole-game pass requests one exact position at a time, including unscored PGN history.
    pub fn analysis_request(&mut self, game_id: u64, revision: usize, review_deep: Option<bool>) -> Result<AnalysisRequest, String> {
        let current = self.current.as_ref().ok_or("请先开始新局。")?.clone();
        if current.game_id != game_id || revision > current.revision {
            return Err("分析局面与当前棋局不匹配。".into());
        }
        self.analysis_control.cancel();
        self.analysis_control = Arc::new(SearchControl::default());
        let mut positions = Vec::new();
        let mut cached = Vec::new();
        // Include the two preceding plies so both players' moves can be compared.
        let first = if review_deep.is_some() {
            revision
        } else {
            revision.saturating_sub(2)
        };
        for ply in first..=revision {
            if let Some(analysis) = self.analyses.get(&ply).filter(|_| review_deep.is_none()) {
                cached.push(analysis.clone());
            } else if review_deep.is_some() || self.loaded_through.is_none_or(|last| ply > last) {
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
            deep: review_deep.unwrap_or(false),
            engine_path: self.engine_path.clone(),
            game_id,
            control: Arc::clone(&self.analysis_control),
            positions,
            cached,
        })
    }

    fn analysis_line(&mut self, snapshot: &GameSnapshot, pv: Vec<String>) -> Result<Vec<AnalysisStep>, String> {
        let mut line = Vec::new();
        let mut moves = snapshot.moves.clone();
        let mut position = snapshot.position.clone();
        for movement in pv.into_iter().take(5) {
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
        Ok(line)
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
                line = self.analysis_line(&snapshot, evaluation.pv)?;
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
        // Keep verification scores out of the regular chart and saved analysis.
        if !request.deep {
            for analysis in &results {
                self.analyses.insert(analysis.snapshot.revision, analysis.clone());
            }
        }
        results.sort_by_key(|analysis| analysis.snapshot.revision);
        Ok(results)
    }

    // Practice uses its own rules process and never installs a position in the live game.
    pub fn practice_service(&self) -> Self {
        Self::new(self.engine_path.clone())
    }

    pub fn evaluate_practice(&mut self, mut moves: Vec<String>, movement: String) -> Result<PositionAnalysis, String> {
        if moves.iter().any(|m| {
            let b = m.as_bytes();
            b.len() != 4 || !b.chunks_exact(2).all(|sq| (b'a'..=b'i').contains(&sq[0]) && sq[1].is_ascii_digit())
        }) {
            return Err("错题着法格式不正确。".into());
        }
        let before = self.query(&moves)?;
        if before.result != GameResult::Ongoing || !before.legal_moves.contains(&movement) {
            return Err("这一步不合法。".into());
        }
        moves.push(movement);
        let revision = moves.len();
        self.current = Some(GameSnapshot {
            game_id: 0,
            revision,
            player_side: before.turn,
            position: self.query(&moves)?,
            moves,
        });
        let request = self.analysis_request(0, revision, Some(true))?;
        let scores = request.run();
        self.finish_analysis(request, scores)?.pop().ok_or("未能获取练习评分。".into())
    }

    pub fn shutdown(&mut self) {
        self.cancelled.cancel();
        self.analysis_control.cancel();
        self.analyses.clear();
        self.loaded_through = None;
        self.replies = None;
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
    fn all_notations_restore_the_same_game_and_branch_without_overwriting() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = service();
        let path = dir.path().join("棋谱.pgn");
        for (format, line) in [("Chinese", "炮二平五 馬８進７"), ("WXF", "C2.5 H8+7"), ("ICCS", "H2-E2 H9-G7")] {
            let source = format!(
                "[Game \"Chinese Chess\"]\n[Format \"{format}\"]\n1. {line} {{评注}} 2. {} 1-0",
                match format {
                    "Chinese" => "马二进三",
                    "WXF" => "H2+3",
                    _ => "H0-G2",
                }
            );
            std::fs::write(&path, &source).unwrap();
            let active_id = service.current.as_ref().map(|g| g.game_id);
            let preview = service.preview_save(&path).unwrap();
            assert_eq!(service.current.as_ref().map(|g| g.game_id), active_id);
            let loaded = service.load(path.clone()).unwrap();
            let end = &loaded.history[3];
            assert_eq!(preview.position.fen, end.position.fen);
            assert_eq!(preview.moves, end.moves);
            assert_eq!(preview.player_side, end.player_side);
            assert_eq!(end.moves, ["h2e2", "h9g7", "h0g2"]);
            assert_eq!(end.position.result, GameResult::RedWin);
            assert!(loaded.review && !loaded.linked);
            assert!(service.undo_move(end.game_id, 3).is_err());
            assert!(service.branch(end.game_id, 3, Side::Red, Difficulty::Beginner).is_err());
            let branch = service.branch(end.game_id, 1, Side::Black, Difficulty::Challenge).unwrap();
            assert_eq!(branch.history[1].moves, ["h2e2"]);
            assert!(!branch.review && !branch.linked);
            service
                .save_game(dir.path(), branch.history[1].game_id, Some("棋谱".into()))
                .unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
        }
    }

    #[cfg(windows)]
    #[test]
    fn unknown_level_and_invalid_import_preserve_progress() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = service();
        let file = dir.path().join("难度.pgn");
        let data = "[MoveWiseVersion \"1\"]\n[MoveWiseDifficulty \"Future\"]\n[MoveWisePlayerSide \"Red\"]\n1. 炮二平五 *";
        std::fs::write(&file, data).unwrap();
        let game = service.load(file.clone()).unwrap();
        assert!(game.unknown && game.review);
        let id = game.history[1].game_id;
        assert!(service.prepare_search(id, 1).is_err());
        let bad = dir.path().join("bad.pgn");
        std::fs::write(&bad, "1. 炮二平五 炮二平九 2. 无效 *").unwrap();
        assert!(service.load(bad).is_err());
        let resumed = service.branch(id, 1, Side::Black, Difficulty::Intermediate).unwrap();
        assert!(resumed.linked && !resumed.review);
        assert_eq!(resumed.history[1].player_side, Side::Red);
        assert!(service.status().dirty);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), data);
        service.save_game(dir.path(), resumed.history[1].game_id, None).unwrap();
        assert_eq!(saves::read(&file).unwrap().difficulty, Some(Difficulty::Intermediate));
    }

    #[cfg(windows)]
    #[test]
    fn saving_during_search_tracks_content_not_revision() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = service();
        let id = service.new_game(Side::Red, Difficulty::Beginner).unwrap().game_id;
        service.make_move(id, 0, "h2e2".into()).unwrap();
        let request = service.prepare_search(id, 1).unwrap();
        service.save_game(dir.path(), id, Some("中炮".into())).unwrap();
        service.finish_search(request, Ok("h9g7".into())).unwrap();
        assert!(service.status().dirty);
        let before = service.undo_move(id, 2).unwrap();
        assert!(!service.status().dirty);
        let start = service.undo_move(before.game_id, 1).unwrap();
        let id = start.game_id;
        assert!(service.save_game(dir.path(), id, None).is_err());
        service.make_move(id, 0, "b0a2".into()).unwrap();
        assert!(service.status().dirty);
        let original = dir.path().join("中炮.pgn");
        assert!(service.save_game(&original, id, Some("副本".into())).is_err());
        assert!(service.status().dirty);
        assert_eq!(saves::read(&original).unwrap().moves, ["H2-E2"]);
        let other = dir.path().join("新目录");
        service.save_game(&other, id, None).unwrap();
        assert_eq!(saves::read(&original).unwrap().moves, ["B0-A2"]);
        service.save_game(&other, id, Some("新棋局".into())).unwrap();
        service.make_move(id, 1, "h9g7".into()).unwrap();
        service.save_game(dir.path(), id, None).unwrap();
        assert_eq!(saves::read(&original).unwrap().moves.len(), 1);
        assert_eq!(saves::read(&other.join("新棋局.pgn")).unwrap().moves.len(), 2);
    }

    #[cfg(windows)]
    #[test]
    fn saved_analysis_follows_the_position_and_player_side() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = service();
        let start = service.new_game(Side::Black, Difficulty::Intermediate).unwrap();
        let first = service.apply_move("h2e2".into()).unwrap();
        let request = service.prepare_analysis(start.game_id, 1).unwrap();
        let eval = |score, movement: &str| {
            Some(Evaluation {
                score,
                depth: 18,
                nodes: 456,
                pv: vec![movement.into()],
            })
        };
        service
            .finish_analysis(request, Ok(vec![eval(Score::Cp(-35), "h2e2"), eval(Score::Mate(3), "h9g7")]))
            .unwrap();
        service.apply_move("h9g7".into()).unwrap();
        service.save_game(dir.path(), first.game_id, Some("评分".into())).unwrap();
        let path = dir.path().join("评分.pgn");
        let loaded = service.load(path).unwrap();
        assert_eq!(loaded.analyses.len(), 2);
        assert_eq!(loaded.analyses[1].snapshot.game_id, loaded.history[1].game_id);
        assert_eq!(service.analyses[&0].score, Some(Score::Cp(35)));
        let a = &service.analyses[&1];
        assert_eq!(a.score, Some(Score::Mate(3)));
        assert_eq!((a.depth, a.nodes), (18, 456));
        assert_eq!(a.line[0].fen, loaded.history[2].position.fen);
        let id = loaded.history[2].game_id;
        assert!(service.prepare_analysis(id, 2).unwrap().positions.is_empty());
        let branch = service.branch(id, 1, Side::Red, Difficulty::Beginner).unwrap();
        assert_eq!(service.analyses[&0].score, Some(Score::Cp(-35)));
        assert_eq!(service.analyses[&1].score, Some(Score::Mate(-3)));
        assert_eq!(service.analyses[&1].snapshot.game_id, branch.history[1].game_id);
        let opening = service
            .branch(branch.history[1].game_id, 0, Side::Red, Difficulty::Beginner)
            .unwrap();
        assert_eq!(opening.analyses.len(), 1);
    }

    #[test]
    fn practice_checks_the_history_and_preserves_the_live_game() {
        let mut live = service();
        let start = live.new_game(Side::Red, Difficulty::Beginner).unwrap();
        let mut practice = live.practice_service();
        assert!(practice.evaluate_practice(vec!["bad".into()], "b0c2".into()).is_err());
        assert!(practice.evaluate_practice(vec!["h2e2".into()], "b0c2".into()).is_err());
        let answer = practice.evaluate_practice(vec!["h2e2".into()], "h9g7".into()).unwrap();
        assert_eq!(answer.snapshot.player_side, Side::Black);
        assert_eq!(answer.snapshot.moves, ["h2e2", "h9g7"]);
        assert!(answer.score.is_some());
        assert_eq!(live.current.as_ref().unwrap().game_id, start.game_id);
        assert!(live.current.as_ref().unwrap().moves.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn whole_game_pass_can_fill_loaded_history_and_verify_without_overwriting() {
        let mut service = service();
        let id = service.new_game(Side::Red, Difficulty::Beginner).unwrap().game_id;
        service.apply_move("h2e2".into()).unwrap();
        service.loaded_through = Some(1);
        let request = service.analysis_request(id, 1, Some(false)).unwrap();
        assert_eq!(request.positions.len(), 1);
        let results = request.run();
        let base = service.finish_analysis(request, results).unwrap();
        assert_eq!(base[0].snapshot.revision, 1);
        let verify = service.analysis_request(id, 1, Some(true)).unwrap();
        assert!(verify.deep);
        let results = verify.run();
        service.finish_analysis(verify, results).unwrap();
        assert_eq!(service.analyses[&1].nodes, base[0].nodes);
        let pending = service.analysis_request(id, 0, Some(false)).unwrap();
        service.cancel_analysis(id + 1);
        assert!(!pending.control.is_cancelled());
        service.cancel_analysis(id);
        assert!(pending.run().is_err());
        assert!(service.finish_analysis(pending, Ok(vec![])).is_err());
        assert!(service.analysis_request(id, 2, Some(false)).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn unscored_history_stays_empty_but_replayed_moves_can_be_analyzed() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = service();
        let start = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        service.apply_move("h2e2".into()).unwrap();
        service.apply_move("h9g7".into()).unwrap();
        service.save_game(dir.path(), start.game_id, Some("无评分".into())).unwrap();
        let loaded = service.load(dir.path().join("无评分.pgn")).unwrap();
        assert!(loaded.analyses.is_empty());
        let id = loaded.history[2].game_id;
        assert!(service.prepare_analysis(id, 2).unwrap().positions.is_empty());
        let undone = service.undo_move(id, 2).unwrap();
        service.apply_move("h9g7".into()).unwrap();
        let request = service.prepare_analysis(undone.game_id, 2).unwrap();
        assert_eq!(request.positions.len(), 1);
        assert_eq!(request.positions[0].revision, 2);
    }

    #[test]
    fn save_requires_moves_and_records_the_current_game() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = service();
        let start = service.new_game(Side::Red, Difficulty::Intermediate).unwrap();
        assert!(service.save_game(dir.path(), start.game_id, Some("练习".into())).is_err());
        let played = service.make_move(start.game_id, 0, "b0a2".into()).unwrap();
        assert!(service.status().dirty);
        for name in ["练习", "练习 (2)"] {
            let state = service.save_game(dir.path(), start.game_id, Some("练习".into())).unwrap();
            assert_eq!(state.name.as_deref(), Some(name));
            assert!(!state.dirty);
        }
        let path = dir.path().join("练习.pgn");
        let loaded = service.load(path.clone()).unwrap();
        assert_eq!(loaded.history[1].position.fen, played.position.fen);
        assert!(!loaded.review);
        assert_eq!(loaded.difficulty, Some(Difficulty::Intermediate));
        let branch = service
            .branch(loaded.history[1].game_id, 0, Side::Black, Difficulty::Challenge)
            .unwrap();
        assert!(!branch.linked);
        assert_eq!(branch.history.len(), 1);
        assert_eq!(saves::read(&path).unwrap().moves, ["B0-A2"]);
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
        assert!(service.make_move(next.game_id, 1, "b0a2".into()).is_err());
        assert_eq!(service.make_move(next.game_id, 1, "b9a7".into()).unwrap().revision, 2);
    }

    #[cfg(windows)]
    #[test]
    fn stale_games_and_non_moving_sides_are_rejected() {
        let mut service = service();
        let old = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        let black = service.new_game(Side::Black, Difficulty::Beginner).unwrap();
        assert!(service.make_move(old.game_id, 0, "b0a2".into()).is_err());
        assert!(service.make_move(black.game_id, 0, "b9a7".into()).is_err());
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
        assert!(service.make_move(start.game_id, 0, "b0a2".into()).is_err());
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

    #[cfg(windows)]
    #[test]
    fn real_engine_varies_its_response_to_central_cannon_at_all_difficulties() {
        let mut service = service();
        let start = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        let position = service.make_move(start.game_id, 0, "h2e2".into()).unwrap();
        let mut last_move = String::new();
        for difficulty in [Difficulty::Beginner, Difficulty::Intermediate, Difficulty::Challenge] {
            fastrand::seed(20261206);
            let mut choices = std::collections::BTreeSet::new();
            for _ in 0..8 {
                let movement = engine::search(
                    &service.engine_path,
                    &position.moves,
                    difficulty,
                    &Arc::new(SearchControl::default()),
                )
                .unwrap();
                assert!(position.position.legal_moves.contains(&movement));
                choices.insert(movement.clone());
                last_move = movement;
            }
            assert!(choices.len() >= 2, "no opening variety at {difficulty:?}: {choices:?}");
            println!("{difficulty:?}: {choices:?}");
        }
        let request = service.prepare_search(position.game_id, 1).unwrap();
        assert_eq!(service.finish_search(request, Ok(last_move)).unwrap().revision, 2);
    }

    #[cfg(windows)]
    #[test]
    fn candidate_scores_use_the_player_perspective_for_both_sides() {
        let mut service = service();
        for player_side in [Side::Red, Side::Black] {
            let start = service.new_game(player_side, Difficulty::Beginner).unwrap();
            let (state, movement) = if player_side == Side::Red {
                (service.make_move(start.game_id, 0, "h2e2".into()).unwrap(), "b9a7")
            } else {
                (start, "b0a2")
            };
            for score in [Score::Cp(120), Score::Cp(-120), Score::Cp(0), Score::Mate(3), Score::Mate(-3)] {
                let request = service.prepare_search(state.game_id, state.revision).unwrap();
                let evaluation = Evaluation {
                    depth: 1,
                    nodes: 1,
                    score: score.clone(),
                    pv: vec![movement.into()],
                };
                let replies = service.finish_candidates(request, Ok(vec![evaluation])).unwrap();
                assert_eq!(replies.choices[0].score, score.reversed(), "player side: {player_side:?}");
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn manual_computer_moves_can_use_legal_moves_outside_the_candidates() {
        let mut service = service();
        for side in [Side::Red, Side::Black] {
            let mut state = service.new_game(side, Difficulty::Beginner).unwrap();
            if state.position.turn == side {
                state = service.make_move(state.game_id, 0, "h2e2".into()).unwrap();
            }
            let offered = state.position.legal_moves[0].clone();
            let manual = state.position.legal_moves[1].clone();
            let request = service.prepare_search(state.game_id, state.revision).unwrap();
            service
                .finish_candidates(
                    request,
                    Ok(vec![Evaluation {
                        score: Score::Cp(12),
                        depth: 1,
                        nodes: 1,
                        pv: vec![offered],
                    }]),
                )
                .unwrap();
            assert!(service.make_move(state.game_id, state.revision, "a0a9".into()).is_err());
            let next = service.make_move(state.game_id, state.revision, manual.clone()).unwrap();
            assert_eq!(next.revision, state.revision + 1);
            assert_eq!(next.moves.last(), Some(&manual));
            assert_eq!(next.position.turn, side);
            assert_eq!(next.player_side, side);
            assert!(service.replies.is_none());
            assert!(service.choose_reply(state.game_id, state.revision, manual).is_err());
        }
    }

    #[cfg(windows)]
    #[test]
    fn undo_rewinds_each_ply_without_a_limit_and_reopens_terminal_games() {
        let mut service = service();
        assert!(service.undo_move(1, 0).is_err());
        for side in [Side::Red, Side::Black] {
            let mut history = vec![service.new_game(side, Difficulty::Beginner).unwrap()];
            for movement in "b0a2 b9a7 a2b0 a7b9 b0a2 b9a7 a2b0 a7b9".split_whitespace() {
                history.push(service.apply_move(movement.into()).unwrap());
            }
            let mut state = history.pop().unwrap();
            assert_eq!(state.position.result, GameResult::Draw);
            for expected in history.into_iter().rev() {
                let previous_id = state.game_id;
                state = service.undo_move(state.game_id, state.revision).unwrap();
                assert_ne!(state.game_id, previous_id);
                assert_eq!(state.revision, expected.revision);
                assert_eq!(state.moves, expected.moves);
                assert_eq!(state.position.fen, expected.position.fen);
                assert_eq!(state.position.legal_moves, expected.position.legal_moves);
                assert_eq!(state.position.turn, expected.position.turn);
                assert_eq!(state.position.result, GameResult::Ongoing);
                assert_eq!(state.player_side, side);
            }
            assert_eq!(state.revision, 0);
            assert!(service.undo_move(state.game_id, 0).is_err());
            // Continuing play does not consume a quota of future takebacks.
            let next = service.apply_move("h2e2".into()).unwrap();
            assert_eq!(service.undo_move(next.game_id, 1).unwrap().revision, 0);
        }
    }

    #[cfg(windows)]
    #[test]
    fn undo_discards_old_work_even_after_the_same_ply_is_reached_again() {
        let mut service = service();
        let start = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        let old = service.make_move(start.game_id, 0, "b0a2".into()).unwrap();
        let analysis = service.prepare_analysis(old.game_id, 1).unwrap();
        let search = service.prepare_search(old.game_id, 1).unwrap();
        let restored = service.undo_move(old.game_id, 1).unwrap();
        assert!(analysis.control.is_cancelled());
        assert!(search.cancelled.is_cancelled());
        let branch = service.make_move(restored.game_id, 0, "h2e2".into()).unwrap();
        let fresh = service.prepare_search(branch.game_id, 1).unwrap();
        assert!(service.finish_search(search, Ok("h9g7".into())).is_err());
        assert!(service.finish_analysis(analysis, Ok(vec![])).is_err());
        assert!(service.undo_move(old.game_id, 1).is_err());
        assert!(service.choose_reply(old.game_id, 1, "h9g7".into()).is_err());
        assert!(service.thinking, "old work must not clear the new search");
        let next = service.finish_search(fresh, Ok("h9g7".into())).unwrap();
        assert_eq!(next.moves, ["h2e2", "h9g7"]);
    }

    #[cfg(windows)]
    #[test]
    fn undo_trims_analysis_cache_and_discards_candidate_previews() {
        let mut service = service();
        let start = service.new_game(Side::Red, Difficulty::Intermediate).unwrap();
        let state = service.make_move(start.game_id, 0, "h2e2".into()).unwrap();
        for snapshot in [start.clone(), state.clone()] {
            service.analyses.insert(
                snapshot.revision,
                PositionAnalysis {
                    snapshot,
                    score: Some(Score::Cp(12)),
                    depth: 1,
                    nodes: 1,
                    line: vec![],
                },
            );
        }
        let request = service.prepare_search(state.game_id, 1).unwrap();
        service
            .finish_candidates(
                request,
                Ok(vec![Evaluation {
                    score: Score::Cp(12),
                    depth: 1,
                    nodes: 1,
                    pv: vec!["h9g7".into()],
                }]),
            )
            .unwrap();
        assert!(service.replies.is_some());
        let restored = service.undo_move(state.game_id, 1).unwrap();
        assert!(service.replies.is_none());
        assert!(!service.thinking);
        assert_eq!(service.analyses.len(), 1);
        assert_eq!(service.analyses[&0].snapshot.game_id, restored.game_id);
        assert_eq!(service.analyses[&0].snapshot.position.fen, start.position.fen);
    }

    #[cfg(windows)]
    #[test]
    fn failed_undo_preserves_the_current_game_and_can_retry() {
        let mut service = service();
        let start = service.new_game(Side::Red, Difficulty::Beginner).unwrap();
        let state = service.make_move(start.game_id, 0, "b0a2".into()).unwrap();
        assert!(service.undo_move(state.game_id, 0).is_err());
        let request = service.prepare_search(state.game_id, 1).unwrap();
        let engine_path = service.engine_path.clone();
        service.engine = None;
        service.engine_path = PathBuf::from("missing-undo-engine.exe");
        assert!(service.undo_move(state.game_id, 1).is_err());
        let current = service.current.as_ref().unwrap();
        assert_eq!(current.game_id, state.game_id);
        assert_eq!(current.position.fen, state.position.fen);
        assert!(service.thinking);
        assert!(!request.cancelled.is_cancelled());
        service.engine_path = engine_path;
        assert_eq!(service.undo_move(state.game_id, 1).unwrap().revision, 0);
    }

    #[cfg(windows)]
    #[test]
    fn scored_candidates_do_not_move_until_the_user_confirms() {
        let mut service = service();
        let start = service.new_game(Side::Red, Difficulty::Intermediate).unwrap();
        let state = service.make_move(start.game_id, 0, "h2e2".into()).unwrap();
        let request = service.prepare_search(state.game_id, state.revision).unwrap();
        let evaluations = request.candidates().unwrap();
        let scores: Vec<_> = evaluations.iter().map(|evaluation| evaluation.score.clone()).collect();
        let replies = service.finish_candidates(request, Ok(evaluations)).unwrap();
        assert_eq!(replies.choices.len(), 3);
        assert_eq!(service.current.as_ref().unwrap().revision, 1);
        assert_eq!(service.current.as_ref().unwrap().position.fen, state.position.fen);
        for (candidate, score) in replies.choices.iter().zip(scores) {
            assert_eq!(candidate.score, score.reversed());
            assert!(state.position.legal_moves.contains(&candidate.movement));
        }
        let unoffered = state
            .position
            .legal_moves
            .iter()
            .find(|movement| !replies.choices.iter().any(|choice| &choice.movement == *movement))
            .unwrap()
            .clone();
        assert!(service.choose_reply(state.game_id, 1, unoffered).is_err());
        assert!(
            service
                .choose_reply(state.game_id + 1, 1, replies.choices[1].movement.clone())
                .is_err()
        );
        let chosen = &replies.choices[1];
        let next = service.choose_reply(state.game_id, 1, chosen.movement.clone()).unwrap();
        assert_eq!(next.revision, 2);
        assert_eq!(next.position.turn, Side::Red);
        assert_eq!(next.position.fen, chosen.fen);
        assert!(service.replies.is_none());
        assert!(service.choose_reply(state.game_id, 1, chosen.movement.clone()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn candidate_failures_retry_and_old_results_cannot_affect_new_games() {
        let mut service = service();
        let start = service.new_game(Side::Black, Difficulty::Beginner).unwrap();
        let failed = service.prepare_search(start.game_id, 0).unwrap();
        assert!(service.finish_candidates(failed, Err("search failed".into())).is_err());
        assert!(!service.thinking);
        assert_eq!(service.current.as_ref().unwrap().revision, 0);
        let request = service.prepare_search(start.game_id, 0).unwrap();
        let evaluation = Evaluation {
            depth: 1,
            nodes: 1,
            score: Score::Cp(12),
            pv: vec!["b0a2".into()],
        };
        assert!(
            service
                .finish_candidates(request, Ok(vec![evaluation.clone(), evaluation.clone()]))
                .is_err()
        );
        assert!(service.replies.is_none());
        let request = service.prepare_search(start.game_id, 0).unwrap();
        let replies = service.finish_candidates(request, Ok(vec![evaluation.clone()])).unwrap();
        assert_eq!(replies.choices.len(), 1);
        assert_eq!(replies.choices[0].score, Score::Cp(-12));
        let old = service.prepare_search(start.game_id, 0).unwrap();
        let new = service.new_game(Side::Black, Difficulty::Challenge).unwrap();
        let fresh = service.prepare_search(new.game_id, 0).unwrap();
        assert!(service.finish_candidates(old, Ok(vec![evaluation])).is_err());
        assert!(service.thinking);
        assert!(service.choose_reply(start.game_id, 0, "b0a2".into()).is_err());
        service.end_game(new.game_id);
        assert!(service.finish_candidates(fresh, Err("cancelled".into())).is_err());
    }
}
