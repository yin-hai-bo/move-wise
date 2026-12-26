import assert from "node:assert/strict";
import test from "node:test";
import { START_FEN } from "../src/chess/board.ts";
import { compareLines } from "../src/linePreview.ts";

const cannonFen = "rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/1C2C4/9/RNBAKABNR b - - 1 1";
const horseFen = "rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/1CN4C1/9/R1BAKABNR b - - 1 1";
const captureFen = "rnbakabnr/9/7c1/p1p1p1p1p/9/9/P1P1P1P1P/1C2C4/9/RcBAKABNR w - - 2 2";
const step = (movement, fen, in_check = false) => ({ movement, fen, in_check, result: "ongoing" });
const before = {
  game_id: 1, player_side: "red", revision: 0, moves: [], fen: START_FEN, result: "ongoing",
  score: { kind: "cp", value: 70 }, line: [step("b0c2", horseFen)],
};
const after = {
  ...before, revision: 1, moves: ["h2e2"], fen: cannonFen, in_check: false,
  score: { kind: "cp", value: -60 }, line: [step("b7b0", captureFen)],
};

test("both branches share the starting position and only the first played move comes from history", () => {
  const original = structuredClone([before, after]);
  const comparison = compareLines(before, after);
  assert.equal(comparison.before.fen, START_FEN);
  assert.equal(comparison.ply, 1);
  assert.deepEqual(comparison.played.frames.map(frame => frame.fen), [cannonFen, captureFen]);
  assert.deepEqual(comparison.recommended.frames.map(frame => frame.fen), [horseFen]);
  assert.deepEqual(comparison.played.moves, ["炮二平五", "炮2进7"]);
  assert.equal(comparison.played.caption, "炮二平五 -0.60");
  assert.equal(comparison.recommended.caption, "马八进七 +0.70");
  assert.deepEqual([before, after], original);
});

test("mark the first capture and check independently and preserve the mate perspective", () => {
  const mate = value => ({ kind: "mate", value });
  const result = compareLines({ ...before, score: mate(2) }, {
    ...after, score: mate(-2), line: [step("b7b0", captureFen, true), step("a0b0", START_FEN, true)],
  });
  assert.equal(result.recommended.hints[0], "己方有杀棋");
  assert.equal(result.played.hints[0], "对手有杀棋");
  assert.match(result.played.hints[1], /吃.+将军/);
  assert.equal(result.played.hints[2], "");
});

test("a terminal played move stops the line and uses the rule result", () => {
  const result = compareLines(before, { ...after, result: "draw", line: [], score: { kind: "cp", value: 0 } });
  assert.deepEqual(result.played.hints, ["和棋"]);
  assert.equal(result.played.caption, "炮二平五");
});

test("skip identical moves, incomplete analysis and unrelated positions", () => {
  assert.equal(compareLines({ ...before, line: [step("h2e2", cannonFen)] }, after), null);
  assert.equal(compareLines({ ...before, line: [] }, after), null);
  for (const fields of [{ game_id: 2 }, { player_side: "black" }, { revision: 2 }, { line: [] }]) {
    assert.equal(compareLines(before, { ...after, ...fields }), null);
  }
  assert.equal(compareLines(after, { ...after, revision: 2, moves: ["b0c2", "h9g7"] }), null);
});
