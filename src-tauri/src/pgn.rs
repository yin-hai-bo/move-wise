use crate::{
    engine::{Difficulty, Score},
    game::{GameResult, Side},
};
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Debug, Clone, PartialEq)]
pub struct SavedAnalysis {
    pub score: Option<Score>, // Red's perspective.
    pub depth: u32,
    pub nodes: u64,
    pub pv: Vec<String>,
}

impl SavedAnalysis {
    fn comment(&self) -> String {
        let score = match self.score {
            Some(Score::Cp(n)) => format!("{:.2}", f64::from(n) / 100.0),
            Some(Score::Mate(n)) => format!("#{n}"),
            None => "-".into(),
        };
        format!(
            " {{[%eval {score}] [%depth {}] [%nodes {}] [%pv {}]}}",
            self.depth,
            self.nodes,
            self.pv.join(" ")
        )
    }

    fn parse(comment: &str) -> Option<Self> {
        let (score, rest) = comment.strip_prefix("[%eval ")?.split_once("] [%depth ")?;
        let (depth, rest) = rest.split_once("] [%nodes ")?;
        let (nodes, pv) = rest.split_once("] [%pv ")?;
        let score = match score {
            "-" => None,
            s if s.starts_with('#') => Some(Score::Mate(s[1..].parse().ok()?)),
            s => {
                let (whole, fraction) = s.split_once('.')?;
                if fraction.len() != 2 {
                    return None;
                }
                Some(Score::Cp(format!("{whole}{fraction}").parse().ok()?))
            }
        };
        Some(Self {
            score,
            depth: depth.parse().ok()?,
            nodes: nodes.parse().ok()?,
            pv: pv.strip_suffix(']')?.split_whitespace().take(5).map(String::from).collect(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub name: String,
    pub date: String,
    pub side: Option<Side>,
    pub difficulty: Option<Difficulty>,
    pub native: bool,
    pub result: GameResult,
    pub format: String,
    pub moves: Vec<String>,
    pub analyses: BTreeMap<usize, SavedAnalysis>,
}

pub fn difficulty_id(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Beginner => "Beginner",
        Difficulty::Intermediate => "Intermediate",
        Difficulty::Challenge => "Challenge",
    }
}

impl Record {
    pub fn encode(&self) -> String {
        let (side, red, black) = if self.side == Some(Side::Red) {
            ("Red", "玩家", "Move Wise")
        } else {
            ("Black", "Move Wise", "玩家")
        };
        let result = match self.result {
            GameResult::Ongoing => "*",
            GameResult::RedWin => "1-0",
            GameResult::BlackWin => "0-1",
            GameResult::Draw => "1/2-1/2",
        };
        let mut text = format!(
            r#"[Game "Chinese Chess"]
[Event "{}"]
[Date "{}"]
[Red "{red}"]
[Black "{black}"]
[Result "{result}"]
[Format "ICCS"]
[MoveWisePlayerSide "{side}"]
[MoveWiseDifficulty "{}"]
[MoveWiseVersion "1"]

"#,
            self.name.replace('\\', "\\\\").replace('"', "\\\""),
            self.date,
            difficulty_id(self.difficulty.expect("saving a playable game"))
        );
        if let Some(a) = self.analyses.get(&0) {
            text.push_str(a.comment().trim());
            text.push('\n');
        }
        for (i, pair) in self.moves.chunks(2).enumerate() {
            text.push_str(&format!("{}.", i + 1));
            for (j, m) in pair.iter().enumerate() {
                let m = m.to_ascii_uppercase();
                text.push_str(&format!(" {}-{}", &m[..2], &m[2..]));
                if let Some(a) = self.analyses.get(&(2 * i + j + 1)) {
                    text.push_str(&a.comment());
                }
            }
            text.push('\n');
        }
        text + result + "\n"
    }
}

pub fn parse(input: &str) -> Result<Record, String> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^\[\s*(\w+)\s+"((?:\\.|[^"\\])*)"\s*\]$"#).unwrap());
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+\.{1,3}").unwrap());
    let mut tags = std::collections::HashMap::new();
    let mut moves = Vec::new();
    let mut end = None;
    let mut comment = false;
    let mut note = String::new();
    let mut analyses = BTreeMap::new();
    let mut depth = 0;
    for line in input.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if !comment && depth == 0 && line.starts_with('[') {
            let cap = TAG.captures(line).ok_or("棋谱标签格式错误。")?;
            if !moves.is_empty() || end.is_some() || tags.contains_key(&cap[1]) {
                return Err("暂不支持多局棋谱或重复标签。".into());
            }
            tags.insert(cap[1].to_string(), cap[2].replace("\\\"", "\"").replace("\\\\", "\\"));
            continue;
        }
        let mut body = String::new();
        let mut chunks = Vec::new();
        for c in line.chars() {
            if comment {
                if c == '}' {
                    comment = false;
                    if depth == 0
                        && let Some(a) = SavedAnalysis::parse(&note)
                    {
                        chunks.push((std::mem::take(&mut body), Some(a)));
                    }
                    note.clear();
                } else {
                    note.push(c);
                }
                continue;
            }
            match c {
                ';' => break,
                '{' => {
                    comment = true;
                    body.push(' ');
                }
                '(' => {
                    depth += 1;
                    body.push(' ');
                }
                ')' if depth > 0 => depth -= 1,
                _ if depth == 0 => body.push(c),
                _ => (),
            }
        }
        chunks.push((body, None));
        for (body, note) in chunks {
            for word in body.split_whitespace() {
                let token = NUMBER.replace(word, "");
                let m = token.trim_end_matches(['!', '?', '！', '？', '#']);
                if m.is_empty() || m == "..." || m.starts_with('$') {
                    continue;
                }
                if end.is_some() {
                    return Err("结果后还有着法，暂不支持多局棋谱。".into());
                }
                if matches!(m, "*" | "1-0" | "0-1" | "1/2-1/2") {
                    end = Some(m.to_owned());
                } else {
                    moves.push(m.to_owned());
                }
            }
            if let Some(a) = note {
                analyses.insert(moves.len(), a);
            }
        }
    }
    if comment || depth != 0 || moves.is_empty() {
        return Err("棋谱为空或注释未结束。".into());
    }
    let get = |key: &str| tags.get(key).map(String::as_str).unwrap_or("");
    if !matches!(get("Game"), "" | "Chinese Chess") {
        return Err("仅支持中国象棋。".into());
    }
    if let Some(fen) = tags.get("FEN") {
        let mut fields = fen.split_whitespace();
        if fields
            .next()
            .map(|s| s.replace('h', "n").replace('H', "N").replace('e', "b").replace('E', "B"))
            .as_deref()
            != Some("rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/1C5C1/9/RNBAKABNR")
            || !matches!(fields.next(), Some("w" | "r"))
        {
            return Err("暂不支持特殊起始局面。".into());
        }
    }
    let format = match get("Format").to_ascii_lowercase().as_str() {
        "" | "chinese" => "Chinese",
        "iccs" => "ICCS",
        "wxf" => "WXF",
        _ => return Err("不支持的记谱格式。".into()),
    };
    let side = match get("MoveWisePlayerSide") {
        "Red" => Some(Side::Red),
        "Black" => Some(Side::Black),
        _ => None,
    };
    let difficulty = [Difficulty::Beginner, Difficulty::Intermediate, Difficulty::Challenge]
        .into_iter()
        .find(|&d| difficulty_id(d) == get("MoveWiseDifficulty"));
    let native = get("MoveWiseVersion") == "1" && side.is_some() && !get("MoveWiseDifficulty").is_empty();
    if let (Some(tag), Some(marker)) = (tags.get("Result"), &end) {
        if tag != marker {
            return Err("棋谱标签和结尾的结果不一致。".into());
        }
    }
    let result = match tags.get("Result").or(end.as_ref()).map(String::as_str) {
        Some("1-0") => GameResult::RedWin,
        Some("0-1") => GameResult::BlackWin,
        Some("1/2-1/2") => GameResult::Draw,
        Some("*") | None => GameResult::Ongoing,
        _ => return Err("对局结果无效。".into()),
    };
    Ok(Record {
        name: get("Event").into(),
        date: get("Date").into(),
        side,
        difficulty,
        native,
        result,
        format: format.into(),
        moves,
        analyses,
    })
}

fn normalize(c: char) -> char {
    match c {
        '０'..='９' => char::from_digit(c as u32 - '０' as u32, 10).unwrap(),
        '车' | '車' | '俥' => 'R',
        '马' | '馬' | '傌' | 'N' => 'H',
        '相' | '象' | 'B' => 'E',
        '仕' | '士' => 'A',
        '帅' | '帥' | '将' | '將' => 'K',
        '炮' | '砲' => 'C',
        '卒' | '兵' => 'P',
        '进' | '進' | '前' => '+',
        '退' | '后' | '後' => '-',
        '平' | '中' | '=' => '.',
        _ => "一二三四五六七八九"
            .chars()
            .position(|n| n == c)
            .map_or(c, |n| char::from(b'1' + n as u8)),
    }
}

// Match against legal moves so notation never bypasses the rule engine.
pub fn resolve(format: &str, token: &str, fen: &str, legal: &[String]) -> Option<String> {
    if format == "ICCS" {
        let m = token.to_ascii_lowercase();
        let m = if m.as_bytes().get(2) == Some(&b'-') {
            m.replacen('-', "", 1)
        } else {
            m
        };
        return legal.contains(&m).then_some(m);
    }
    let [a, b, op, n]: [char; 4] = token
        .chars()
        .map(|c| normalize(c.to_ascii_uppercase()))
        .collect::<Vec<_>>()
        .try_into()
        .ok()?;
    let mut pieces = Vec::new();
    for (row, line) in fen.split_whitespace().next()?.split('/').enumerate() {
        let mut x = 0;
        for c in line.chars() {
            if let Some(k) = c.to_digit(10) {
                x += k as i32;
            } else {
                pieces.push((x, 9 - row as i32, c));
                x += 1;
            }
        }
    }
    let mut found = None;
    for m in legal {
        let &[x, y, u, v] = m.as_bytes() else { continue };
        let (x, y, u, v) = (x as i32 - 97, y as i32 - 48, u as i32 - 97, v as i32 - 48);
        let &(_, _, piece) = pieces.iter().find(|&&(i, j, _)| (i, j) == (x, y))?;
        let red = piece.is_ascii_uppercase();
        let kind = normalize(piece.to_ascii_uppercase());
        let file = |i| if red { 9 - i } else { i + 1 };
        let digit = |i: i32| char::from(b'0' + i as u8);
        let action = if v == y {
            '.'
        } else if (v > y) == red {
            '+'
        } else {
            '-'
        };
        if action != op || digit(if x == u { (v - y).abs() } else { file(u) }) != n {
            continue;
        }
        let same: Vec<_> = pieces.iter().filter(|&&(i, _, p)| i == x && p == piece).collect();
        let rank = same.iter().filter(|&&&(_, j, _)| if red { j > y } else { j < y }).count();
        let order = if rank == 0 {
            '+'
        } else if rank + 1 == same.len() {
            '-'
        } else if same.len() == 3 {
            '.'
        } else {
            digit(rank as i32 + 1)
        };
        let col = digit(file(x));
        let normal = a == kind && b == col;
        let stacked = same.len() > 1
            && ((a == order && (b == kind || (kind == 'P' && b == col)))
                || (a == kind && b == order)
                || (kind == 'P' && a == digit(rank as i32 + 1) && b == col));
        if normal || stacked {
            if found.is_some() {
                return None;
            }
            found = Some(m.clone());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_collections_and_handicap_start() {
        // Handicap example in https://www.xqbase.com/protocol/cchess_pgn.htm
        let sample = "[FEN \"rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/9/1C5C1/9/RN2K2NR r - - 0 1\"]\n1. 炮八平五 炮８平５";
        assert!(parse(sample).unwrap_err().contains("特殊"));
        assert!(
            parse("1. 炮二平五 *\n[Game \"Chinese Chess\"]\n1. 马二进三 *")
                .unwrap_err()
                .contains("多局")
        );
        assert!(parse("1. 炮二平五 * 1. 马二进三 *").is_err());
        assert!(parse("1. 炮二平五 {未结束").is_err());
    }
    #[test]
    fn only_main_line_analysis_is_attached_to_its_ply() {
        let note = "{[%eval -0.03] [%depth 12] [%nodes 123] [%pv b0a2]}";
        let r = parse(&format!("1. H2-E2 (1. B0-A2 {note}) H9-G7 {note} 2. B0-A2 *")).unwrap();
        assert_eq!(r.analyses.len(), 1);
        assert_eq!(r.analyses[&2].score, Some(Score::Cp(-3)));
        assert_eq!(r.moves.len(), 3);
    }

    #[test]
    fn comments_variations_and_bom() {
        let r = parse("\u{feff}[Event \"中国象棋\"]\r\n1.炮二平五 {评注\n第二行} (1. 马二进三) 马８进７ ;说明\n*").unwrap();
        assert_eq!(r.name, "中国象棋");
        assert_eq!(r.moves, ["炮二平五", "马８进７"]);
    }
    #[test]
    fn stacked_rooks_are_disambiguated() {
        let fen = "9/9/9/9/9/9/R8/9/9/R8 w";
        let legal = ["a3b3".into(), "a0b0".into()];
        assert_eq!(resolve("Chinese", "前车平八", fen, &legal), Some("a3b3".into()));
        assert_eq!(resolve("WXF", "R-.8", fen, &legal), Some("a0b0".into()));
        assert!(resolve("Chinese", "车九平八", fen, &legal).is_none());
    }
}
