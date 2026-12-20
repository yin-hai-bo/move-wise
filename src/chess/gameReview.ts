import type { GameSnapshot, PositionAnalysis, Side } from "../types/game";

export function showGameReview(game: GameSnapshot, review: boolean, matchMode: boolean) {
  return review || game.result !== "ongoing" || (!matchMode && game.revision > 0);
}

export interface Mistake {
  ply: number;
  side: Side;
  reason: string;
  priority: number;
  loss: number;
}

export interface ReviewMark {
  symbol: "?!" | "?" | "??";
  label: string;
  reason: string;
}

export type ReviewMarks = Record<number, ReviewMark>;

// Index all confirmed mistakes by the ply played, before limiting the summary.
export function reviewMarks(confirmed: Mistake[]): ReviewMarks {
  const marks: ReviewMarks = {};
  for (const { ply, reason, priority, loss } of confirmed) {
    if (priority > 1 || loss >= 300) marks[ply] = { symbol: "??", label: "严重失误", reason };
    else if (loss >= 200) marks[ply] = { symbol: "?", label: "失误", reason };
    else if (loss >= 100) marks[ply] = { symbol: "?!", label: "不够准确", reason };
  }
  return marks;
}

// Scores are stored from the player's perspective. Compare both positions from
// the mover's perspective, keeping forced outcomes separate from centipawns.
function assessment(position: PositionAnalysis, mover: Side) {
  if (position.result === "draw") return 0;
  if (position.result !== "ongoing") return position.result === `${mover}_win` ? Infinity : -Infinity;
  if (!position.score) return null;
  const value = position.score.value * (position.player_side === mover ? 1 : -1);
  if (position.score.kind === "mate") return value > 0 ? Infinity : -Infinity;
  return value;
}

export function mistake(before: PositionAnalysis, after: PositionAnalysis): Mistake | null {
  const side = before.turn;
  const ply = after.revision;
  if (before.result !== "ongoing" || before.game_id !== after.game_id || before.player_side !== after.player_side ||
      before.revision + 1 !== ply || before.line[0]?.movement === after.moves[ply - 1]) return null;
  const start = assessment(before, side);
  const end = assessment(after, side);
  if (start === null || end === null || start <= end) return null;
  const ownMove = side === before.player_side;
  if (end === -Infinity) {
    const reason = after.result === "ongoing"
      ? (ownMove ? "对手有杀棋" : "己方有杀棋")
      : (ownMove ? "己方判负" : "对手判负");
    return { ply, side, priority: 3, loss: 0, reason };
  }
  if (start === Infinity) return { ply, side, priority: 2, loss: 0, reason: ownMove ? "己方错失杀棋" : "对手错失杀棋" };
  const loss = start - end;
  if (loss < 100) return null;
  const reason = after.result === "draw"
    ? (ownMove ? "己方优势转和" : "己方劣势转和")
    : `己方${ownMove ? "下降" : "上升"} ${(loss / 100).toFixed(2)} 分`;
  return { ply, side, reason, priority: 1, loss };
}

export function topMistakes(items: Mistake[], side: Side) {
  return items.filter(item => item.side === side)
    .sort((a, b) => b.priority - a.priority || b.loss - a.loss || a.ply - b.ply).slice(0, 3);
}

export function matchingPosition(game: GameSnapshot, item: PositionAnalysis, ply: number) {
  return item.game_id === game.game_id && item.player_side === game.player_side && item.revision === ply &&
    item.moves.length === ply && item.moves.every((move, index) => game.moves[index] === move);
}

export async function analyzeGame(game: GameSnapshot, regular: Map<number, PositionAnalysis>, deep: Map<number, PositionAnalysis>,
  search: (ply: number, verify: boolean) => Promise<PositionAnalysis>,
  progress: (phase: string, done: number, total: number) => void, signal: AbortSignal) {
  async function fill(plies: number[], verify: boolean) {
    const cache = verify ? deep : regular;
    const phase = verify ? "复核局面" : "分析局面";
    let done = 0;
    progress(phase, done, plies.length);
    for (const ply of plies) {
      signal.throwIfAborted();
      const cached = cache.get(ply);
      if (!cached || !matchingPosition(game, cached, ply)) {
        const result = await search(ply, verify);
        signal.throwIfAborted();
        if (!result || !matchingPosition(game, result, ply)) throw new Error("分析结果与当前棋谱不匹配。");
        cache.set(ply, result);
      }
      progress(phase, ++done, plies.length);
    }
  }

  const plies = Array.from({ length: game.revision + 1 }, (_, ply) => ply);
  await fill(plies, false);
  const suspects = plies.slice(1).filter(ply => mistake(regular.get(ply - 1)!, regular.get(ply)!));
  const verify = [...new Set(suspects.flatMap(ply => [ply - 1, ply]))];
  if (verify.length) await fill(verify, true);
  const confirmed: Mistake[] = [];
  for (const ply of suspects) {
    const item = mistake(deep.get(ply - 1)!, deep.get(ply)!);
    if (item) confirmed.push(item);
  }
  return confirmed;
}
