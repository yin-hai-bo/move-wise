import type { GameSnapshot, PositionAnalysis } from "../types/game";

export function scoreOutcome(analysis: PositionAnalysis | undefined) {
  if (!analysis) return null;
  if (analysis.result === "draw") return "和棋";
  if (analysis.result === "red_win" || analysis.result === "black_win") return analysis.result === `${analysis.player_side}_win` ? "胜利" : "失败";
  if (analysis.score?.kind === "mate") return analysis.score.value > 0 ? "胜利" : "失败";
  return null;
}

export function scoreHistory(snapshot: GameSnapshot | null, analyses: PositionAnalysis[]) {
  const byRevision = new Map(analyses
    .filter(item => item.game_id === snapshot?.game_id && item.player_side === snapshot.player_side)
    .map(item => [item.revision, item]));
  const points = Array.from({ length: snapshot?.revision ?? 0 }, (_, index) => {
    const revision = index + 1;
    const analysis = byRevision.get(revision);
    const outcome = scoreOutcome(analysis);
    return { revision, analysis, outcome, value: !outcome && analysis?.score?.kind === "cp" ? analysis.score.value / 100 : null };
  });
  // 连续相同的结果只在最后一步标注，悬停仍显示每步的原始评分。
  for (const [index, point] of points.entries()) {
    if (point.outcome === points[index + 1]?.outcome) point.outcome = null;
  }
  const limit = Math.max(0.01, ...points.map(point => Math.abs(point.value ?? 0)));
  return { points, limit };
}
