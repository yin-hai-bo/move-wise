import { scoreText } from "./commentary.ts";
import type { ReviewMark } from "./gameReview";
import type { GameSnapshot, PositionAnalysis } from "../types/game";

export function scoreOutcome(analysis: PositionAnalysis | undefined) {
  if (!analysis) return null;
  if (analysis.result === "draw") return "和棋";
  if (analysis.result === "red_win" || analysis.result === "black_win") return analysis.result === `${analysis.player_side}_win` ? "胜利" : "失败";
  if (analysis.score?.kind === "mate") return "有杀";
  return null;
}

export function scoreLabel(revision: number, move: string, analysis?: PositionAnalysis, mark?: ReviewMark) {
  const score = analysis?.score ? scoreText(analysis.score) : scoreOutcome(analysis) ?? "暂无评分";
  const label = `第 ${revision} 步 · ${revision % 2 ? "红方" : "黑方"} ${move} · ${score}`;
  return mark ? `${label} · ${mark.symbol} ${mark.label}（复核：${mark.reason}）` : label;
}

export function reviewTarget(key: string, revision: number, count: number) {
  switch (key) {
    case "ArrowLeft": return Math.max(1, revision - 1);
    case "ArrowRight": return Math.min(count, revision + 1);
    case "Home": return 1;
    case "End": return count;
    case "Enter":
    case " ": return revision;
  }
}

export function scoreHistory(snapshot: GameSnapshot | null, analyses: PositionAnalysis[]) {
  const byRevision = new Map(analyses
    .filter(item => item.game_id === snapshot?.game_id && item.player_side === snapshot.player_side)
    .map(item => [item.revision, item]));
  const points = Array.from({ length: snapshot?.revision ?? 0 }, (_, index) => {
    const revision = index + 1;
    const analysis = byRevision.get(revision);
    const outcome = scoreOutcome(analysis);
    const outcomeBelow = outcome === "失败" || (outcome === "有杀" && analysis?.score?.kind === "mate" && analysis.score.value <= 0);
    return { revision, analysis, outcome, outcomeBelow, value: !outcome && analysis?.score?.kind === "cp" ? analysis.score.value / 100 : null };
  });
  // 连续同方向的杀棋只在最后一步标注，若已结束则显示实际结果。
  for (const [index, point] of points.entries()) {
    const next = points[index + 1];
    if (next && point.outcomeBelow === next.outcomeBelow
      && (point.outcome === next.outcome
        || (point.outcome === "有杀" && (next.outcome === "胜利" || next.outcome === "失败")))) point.outcome = null;
  }
  const limit = Math.max(0.01, ...points.map(point => Math.abs(point.value ?? 0)));
  return { points, limit };
}
