import assert from "node:assert/strict";
import test from "node:test";
import { scoreHistory, scoreOutcome } from "../src/chess/scoreHistory.ts";

const snapshot = { game_id: 1, player_side: "black", revision: 3 };
const analysis = (revision, value, overrides = {}) => ({ ...snapshot, revision, score: { kind: "cp", value }, ...overrides });

test("a forced win followed by checkmate labels only the final move", () => {
  const mate = analysis(1, 0, { score: { kind: "mate", value: 1 } });
  const win = analysis(2, 0, { result: "black_win", score: null });
  const { points } = scoreHistory({ ...snapshot, revision: 2 }, [mate, win]);
  assert.deepEqual(points.map(point => point.outcome), [null, "胜利"]);
  assert.equal(scoreOutcome(points[0].analysis), "胜利");
});

test("only consecutive identical outcomes collapse, even when analysis arrives late", () => {
  const mate = revision => analysis(revision, 0, { score: { kind: "mate", value: -1 } });
  const labels = items => scoreHistory(snapshot, items).points.map(point => point.outcome);
  assert.deepEqual(labels([mate(1), mate(3)]), ["失败", null, "失败"]);
  assert.deepEqual(labels([mate(1), mate(3), mate(2)]), [null, null, "失败"]);
  assert.deepEqual(labels([mate(1), analysis(2, 0, { result: "draw" })]), ["失败", "和棋", null]);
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
  assert.equal(result.points[0].outcome, "失败");
});

test("mate and terminal results use victory or defeat in the player's perspective", () => {
  assert.equal(scoreOutcome(analysis(1, 30)), null);
  assert.equal(scoreOutcome(undefined), null);
  assert.equal(scoreOutcome(analysis(1, 0, { score: { kind: "mate", value: 3 } })), "胜利");
  assert.equal(scoreOutcome(analysis(1, 0, { score: { kind: "mate", value: -3 } })), "失败");
  assert.equal(scoreOutcome(analysis(1, 0, { result: "black_win" })), "胜利");
  assert.equal(scoreOutcome(analysis(1, 0, { result: "red_win" })), "失败");
  assert.equal(scoreOutcome(analysis(1, 0, { result: "red_win", player_side: "red" })), "胜利");
  const draw = analysis(1, 0, { result: "draw" });
  assert.equal(scoreOutcome(draw), "和棋");
  assert.equal(scoreHistory({ ...snapshot, revision: 1 }, [draw]).points[0].value, null);
});
