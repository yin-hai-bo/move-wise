import assert from "node:assert/strict";
import test from "node:test";
import { reviewTarget, scoreHistory, scoreLabel, scoreOutcome } from "../src/chess/scoreHistory.ts";

const snapshot = { game_id: 1, player_side: "black", revision: 3 };
const analysis = (revision, value, overrides = {}) => ({ ...snapshot, revision, score: { kind: "cp", value }, ...overrides });

test("history labels identify the mover and distinguish missing scores from zero", () => {
  assert.equal(scoreLabel(1, "炮二平五"), "第 1 步 · 红方 炮二平五 · 暂无评分");
  assert.equal(scoreLabel(2, "马８进７", analysis(2, 0)), "第 2 步 · 黑方 马８进７ · 0.00");
  assert.match(scoreLabel(3, "马二进三", analysis(3, 125)), /\+1\.25$/);
  assert.match(scoreLabel(3, "马二进三", analysis(3, 0, { score: { kind: "mate", value: -3 } })), /−M3$/);
  assert.match(scoreLabel(3, "马二进三", analysis(3, 0, { result: "red_win", score: null })), /失败$/);
});

test("keyboard review selects the position after a move and stays within the chart", () => {
  for (const key of ["Enter", " "]) assert.equal(reviewTarget(key, 2, 4), 2);
  assert.equal(reviewTarget("ArrowLeft", 2, 4), 1);
  assert.equal(reviewTarget("ArrowRight", 2, 4), 3);
  assert.equal(reviewTarget("ArrowLeft", 1, 4), 1);
  assert.equal(reviewTarget("ArrowRight", 4, 4), 4);
  assert.equal(reviewTarget("Home", 3, 4), 1);
  assert.equal(reviewTarget("End", 2, 4), 4);
  assert.equal(reviewTarget("Tab", 2, 4), undefined);
});

test("a forced win followed by checkmate labels only the final move", () => {
  const mate = analysis(1, 0, { score: { kind: "mate", value: 1 } });
  const win = analysis(2, 0, { result: "black_win", score: null });
  const { points } = scoreHistory({ ...snapshot, revision: 2 }, [mate, win]);
  assert.deepEqual(points.map(point => point.outcome), [null, "胜利"]);
  assert.equal(scoreOutcome(points[0].analysis), "有杀");
});

test("only consecutive same-direction mate predictions and results collapse, even when analysis arrives late", () => {
  const mate = revision => analysis(revision, 0, { score: { kind: "mate", value: -1 } });
  const labels = items => scoreHistory(snapshot, items).points.map(point => point.outcome);
  assert.deepEqual(labels([mate(1), mate(3)]), ["有杀", null, "有杀"]);
  assert.deepEqual(labels([mate(1), mate(3), mate(2)]), [null, null, "有杀"]);
  assert.deepEqual(labels([mate(1), analysis(2, 0, { result: "draw" })]), ["有杀", "和棋", null]);
  assert.deepEqual(labels([mate(1), analysis(2, 0, { result: "red_win" })]), [null, "失败", null]);
});

test("each half-move gets a chronological slot and retains the player's score perspective", () => {
  const result = scoreHistory(snapshot, [analysis(3, -230), analysis(0, 10), analysis(1, 120), analysis(2, 0)]);
  assert.deepEqual(result.points.map(point => [point.revision, point.value]), [[1, 1.2], [2, 0], [3, -2.3]]);
  assert.equal(result.limit, 2.3);
});

test("missing scores stay empty and other games or perspectives cannot enter the history", () => {
  const result = scoreHistory(snapshot, [analysis(1, 20, { game_id: 2 }), analysis(2, 80, { player_side: "red" }), analysis(3, 0, { score: null })]);
  assert.deepEqual(result.points.map(point => point.value), [null, null, null]);
  assert.equal(result.limit, 0.01);
});

test("late analysis fills its original slot without adding extra bars", () => {
  const before = scoreHistory(snapshot, [analysis(3, 90)]);
  const after = scoreHistory(snapshot, [analysis(3, 90), analysis(1, -50), analysis(2, 30)]);
  assert.equal(before.points.length, after.points.length);
  assert.deepEqual(after.points.map(point => point.value), [-0.5, 0.3, 0.9]);
});

test("vertical range follows small and large historical scores instead of a one-point floor", () => {
  assert.equal(scoreHistory(snapshot, [analysis(1, 12), analysis(2, -28)]).limit, 0.28);
  assert.equal(scoreHistory(snapshot, [analysis(1, 12), analysis(2, -28), analysis(3, 745)]).limit, 7.45);
  assert.equal(scoreHistory(snapshot, [analysis(1, 0)]).limit, 0.01);
  assert.equal(scoreHistory(snapshot, [analysis(1, 1)]).limit, 0.01);
});

test("a new game has no history and mate scores are never converted to centipawns", () => {
  assert.deepEqual(scoreHistory(null, []).points, []);
  assert.deepEqual(scoreHistory({ ...snapshot, revision: 0 }, [analysis(1, 30)]).points, []);
  const mate = analysis(1, 0, { score: { kind: "mate", value: -3 } });
  const result = scoreHistory({ ...snapshot, revision: 1 }, [mate]);
  assert.equal(result.points[0].value, null);
  assert.deepEqual(result.points[0].analysis.score, mate.score);
  assert.equal(result.points[0].outcome, "有杀");
  assert.equal(result.points[0].outcomeBelow, true);
});

test("mate predictions are distinct from final results in the player's perspective", () => {
  assert.equal(scoreOutcome(analysis(1, 30)), null);
  assert.equal(scoreOutcome(undefined), null);
  assert.equal(scoreOutcome(analysis(1, 0, { score: { kind: "mate", value: 3 } })), "有杀");
  assert.equal(scoreOutcome(analysis(1, 0, { score: { kind: "mate", value: -3 } })), "有杀");
  assert.equal(scoreOutcome(analysis(1, 0, { result: "black_win" })), "胜利");
  assert.equal(scoreOutcome(analysis(1, 0, { result: "red_win" })), "失败");
  assert.equal(scoreOutcome(analysis(1, 0, { result: "red_win", player_side: "red" })), "胜利");
  const draw = analysis(1, 0, { result: "draw" });
  assert.equal(scoreOutcome(draw), "和棋");
  assert.equal(scoreHistory({ ...snapshot, revision: 1 }, [draw]).points[0].value, null);
});

test("opposite mate predictions have the same label on opposite sides of the axis", () => {
  const { points } = scoreHistory(snapshot, [
    analysis(1, 0, { score: { kind: "mate", value: 1 } }),
    analysis(2, 0, { score: { kind: "mate", value: -1 } }),
    analysis(3, 0, { result: "black_win", score: null }),
  ]);
  assert.deepEqual(points.map(point => [point.outcome, point.outcomeBelow]), [
    ["有杀", false], ["有杀", true], ["胜利", false],
  ]);
});

test("a missed winning mate is labeled as a prediction before the eventual loss", () => {
  const { points } = scoreHistory(snapshot, [
    analysis(1, 0, { score: { kind: "mate", value: 1 } }),
    analysis(2, 0, { score: { kind: "mate", value: -1 } }),
    analysis(3, 0, { result: "red_win", score: null }),
  ]);
  assert.deepEqual(points.map(point => point.outcome), ["有杀", null, "失败"]);
});

test("chart labels distinguish the position score from the verified loss", () => {
  const mark = { symbol: "?", label: "失误", reason: "己方下降 2.15 分" };
  assert.equal(scoreLabel(2, "马８进７", analysis(2, 40), mark),
    "第 2 步 · 黑方 马８进７ · +0.40 · ? 失误（复核：己方下降 2.15 分）");
});
