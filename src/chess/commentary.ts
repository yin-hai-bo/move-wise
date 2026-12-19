import { piecesFromFen } from "./board.ts";
import { chineseMove } from "./notation.ts";
import type { AnalysisStep, EngineScore, GameSnapshot, PositionAnalysis } from "../types/game";

const names: Record<string, string> = { 俥: "车", 車: "车", 傌: "马", 馬: "马", 砲: "炮", 將: "将", 帥: "帅" };

export function scoreText(score: EngineScore) {
  return score.kind === "mate" ? `${score.value < 0 ? '−' : ''}M${Math.abs(score.value)}` : `${score.value > 0 ? '+' : ''}${(score.value / 100).toFixed(2)}`;
}

export function describeMove(before: string, movement: string, after: Pick<AnalysisStep, "in_check" | "result">) {
  const pieces = piecesFromFen(before);
  const from = movement.slice(0, 2), to = movement.slice(2);
  const piece = pieces.find(piece => piece.square === from);
  if (!piece) return { text: "这一步改变了子力位置。", tag: "调整子力", marks: [to] };
  const name = names[piece.text] ?? piece.text;
  const captured = pieces.find(target => target.square === to && target.side !== piece.side);
  const red = piece.side === "red";
  const color = red ? "红" : "黑";
  let tag = "调整子力";
  let text: string;
  if (captured) {
    tag = "吃子";
    text = `${color}${name}吃掉了${captured.side === "red" ? "红" : "黑"}方的${names[captured.text] ?? captured.text}。`;
  } else if ((name === "兵" || name === "卒") && (red ? Number(from[1]) < 5 && Number(to[1]) >= 5 : Number(from[1]) > 4 && Number(to[1]) <= 4)) {
    tag = "兵卒过河";
    text = `${color}${name}已经过河，之后可以向前或横向行走，活动范围扩大。`;
  } else if (["马", "车", "炮"].includes(name) && Number(from[1]) === (red ? 0 : 9) && from[1] !== to[1]) {
    tag = "出动子力";
    text = `${color}${name}离开底线，开始向前展开子力。`;
  } else {
    const direction = from[1] === to[1] ? "横向调整" : (Number(to[1]) - Number(from[1])) * (red ? 1 : -1) > 0 ? "向前推进" : "向后回撤";
    text = `${color}${name}${direction}，改变了自身的位置和活动线路。`;
  }
  if (after.in_check) {
    tag = captured ? "吃子将军" : "将军";
    text += "这一步形成将军。";
  }
  if (after.result !== "ongoing") text += "规则引擎已判定本局结束。";
  return { text, tag, marks: [to] };
}

export function scoreView(analysis: PositionAnalysis | undefined) {
  if (!analysis) return { text: "—", label: "等待分析", percent: 50 };
  if (analysis.result !== "ongoing") {
    if (analysis.result === "draw") return { text: "和", label: "本局和棋", percent: 50 };
    const won = analysis.result === `${analysis.player_side}_win`;
    return { text: won ? "胜" : "负", label: won ? "你方获胜" : "对手获胜", percent: won ? 100 : 0 };
  }
  const score = analysis.score;
  if (!score) return { text: "—", label: "暂无评分", percent: 50 };
  if (score.kind === "mate") return { text: scoreText(score), label: score.value > 0 ? "你方有杀棋" : "对手有杀棋", percent: score.value > 0 ? 95 : 5 };
  return {
    text: scoreText(score),
    label: score.value > 150 ? "你方明显占优" : score.value > 40 ? "你方稍优" : score.value < -150 ? "对手明显占优" : score.value < -40 ? "对手稍优" : "局势接近均衡",
    percent: 50 + 45 * Math.tanh(score.value / 400),
  };
}

const meaningfulScoreChange = 30;

function scoreDelta(before: PositionAnalysis | undefined, after: PositionAnalysis | undefined) {
  if (!before || !after || before.game_id !== after.game_id || before.player_side !== after.player_side || after.revision !== before.revision + 1) return null;
  if (before.score?.kind !== "cp" || after.score?.kind !== "cp") return null;
  return after.score.value - before.score.value;
}

export function scoreChange(before: PositionAnalysis | undefined, after: PositionAnalysis | undefined) {
  const delta = scoreDelta(before, after);
  if (delta === null) return null;
  return Math.abs(delta) < meaningfulScoreChange ? "局势估值基本保持" : `局势估值约${delta > 0 ? '上升' : '下降'} ${(Math.abs(delta) / 100).toFixed(2)} 分`;
}

export function scoreDropExplanation(before: PositionAnalysis | undefined, after: PositionAnalysis | undefined) {
  if (!before || !after || before.game_id !== after.game_id || before.player_side !== after.player_side || after.revision !== before.revision + 1) return null;
  if (before.turn !== after.player_side || after.turn === after.player_side) return null;
  const delta = scoreDelta(before, after);
  const opponentMate = after.score?.kind === "mate" && after.score.value < 0;
  const newlyLosing = opponentMate && (before.score?.kind === "cp" || (before.score?.kind === "mate" && before.score.value > 0));
  if (!newlyLosing && (delta === null || delta > -meaningfulScoreChange)) return null;
  if (!after.line.length) return null;

  const lost: string[] = [];
  const taken: string[] = [];
  const played = after.moves[after.revision - 1];
  let fen = after.fen;
  let issue = "";
  const variation = after.line.map((step, index) => {
    const label = chineseMove(fen, step.movement);
    const destination = step.movement.slice(2);
    const target = piecesFromFen(fen).find(piece => piece.square === destination);
    const piece = target && (names[target.text] ?? target.text);
    const opponent = index % 2 === 0;
    if (piece) (opponent ? lost : taken).push(piece);
    if (opponent && !issue && (piece || step.in_check)) {
      const movedPiece = index === 0 && played?.slice(2) === destination;
      const capture = piece ? `吃掉${movedPiece ? '你刚走的' : '你的'}${piece}` : "";
      const effect = [capture, step.in_check ? "将军" : ""].filter(Boolean).join("并");
      issue = `参考变化中，对手${index === 0 ? '可立即' : '随后可'}走${label}，${effect}。`;
    }
    fen = step.fen;
    return `${opponent ? '对手' : '你'}${label}`;
  });

  const exchange = [lost.length ? `你方被吃掉${lost.join('、')}` : "", taken.length ? `对手被吃掉${taken.join('、')}` : ""].filter(Boolean);
  const consequence = newlyLosing ? "这步之后，引擎找到了对手的杀棋。" : exchange.length ? `走完这段参考变化，${exchange.join('，')}。` : "这条参考变化未揭示具体的掉分原因。";
  const alternative = before.line[0]?.movement;
  const comparison = alternative && alternative !== played ? `落子前，引擎推荐${chineseMove(before.fen, alternative)}。` : "";
  return [issue, `${variation.join(' → ')}。`, consequence, comparison].filter(Boolean).join(" ");
}

export function opponentMoveForecast(analysis: PositionAnalysis | undefined) {
  if (!analysis?.line.length || analysis.revision === 0 || analysis.turn !== analysis.player_side || analysis.result !== "ongoing") return null;
  const variation = analysis.line.map((step, index) => {
    const before = index === 0 ? analysis.fen : analysis.line[index - 1].fen;
    return `${index % 2 === 0 ? '你' : '对手'}${chineseMove(before, step.movement)}`;
  });
  const first = analysis.line[0];
  return `引擎给出的一条参考变化是 ${variation.join(' → ')}。在这条变化的第一步，${describeMove(analysis.fen, first.movement, first).text}`;
}

export function responseGuidance(analysis: PositionAnalysis | undefined) {
  if (!analysis?.line.length) return { hint: "", forecast: "" };
  const first = analysis.line[0];
  const label = chineseMove(analysis.fen, first.movement);
  const fact = describeMove(analysis.fen, first.movement, first);
  const second = analysis.line[1];
  const actor = analysis.turn === analysis.player_side ? "你" : "对手";
  return {
    hint: analysis.in_check ? "当前处于被将军状态，必须先应将。可先尝试寻找合法的解将方式。" : first.in_check ? "局面中有可考虑的将军手段，先核对对方会如何解将。" : fact.tag === "吃子" ? "局面中有可考虑的吃子机会，先核对吃子后对方的反击。" : fact.tag === "出动子力" ? "可以优先考虑出动底线子力，增加参与战斗的棋子。" : fact.tag === "兵卒过河" ? "可以考虑推进兵卒过河，扩大其活动范围。" : "留意局部子力的位置与活动线路，结合对方的应手思考下一步。",
    forecast: second ? `在参考变化中，${actor}走${label}后，${actor === '你' ? '对手' : '你'}可能以${chineseMove(first.fen, second.movement)}应对。` : "当前参考变化较短，没有更多可靠的后续着法。",
  };
}

export function lastMoveContext(position: GameSnapshot, before: GameSnapshot | undefined) {
  const movement = position.moves[position.revision - 1];
  if (!movement || !before) return null;
  return { movement, label: chineseMove(before.fen, movement), ...describeMove(before.fen, movement, position) };
}
