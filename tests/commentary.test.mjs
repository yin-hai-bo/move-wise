import assert from "node:assert/strict";
import test from "node:test";
import { describeMove, hasOpponentMoveVariation, lastMoveContext, responseGuidance, scoreChange, scoreDropExplanation, scoreView } from "../src/chess/commentary.ts";
import { START_FEN } from "../src/chess/board.ts";

const afterCannon = "rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/1C2C4/9/RNBAKABNR b - - 1 1";
const afterKnight = "rnbakab1r/9/1c4nc1/p1p1p1p1p/9/9/P1P1P1P1P/1C2C4/9/RNBAKABNR w - - 2 2";
function analysis(overrides = {}) {
  return { game_id: 1, revision: 0, player_side: "red", moves: [], fen: START_FEN, turn: "red", in_check: false, result: "ongoing", reason: "none", applied_moves: 0, legal_moves: [], score: { kind: "cp", value: 50 }, depth: 10, nodes: 1000, line: [], ...overrides };
}

test("score drops after the player's move explain only concrete effects from the engine reply", () => {
  const before = analysis({ line: [{ movement: "b0c2" }] });
  const reply = { movement: "b7b0", fen: "rnbakabnr/9/7c1/p1p1p1p1p/9/9/P1P1P1P1P/1C2C4/9/RcBAKABNR w - - 2 2", in_check: true, result: "ongoing" };
  const after = analysis({ revision: 1, turn: "black", moves: ["h2e2"], fen: afterCannon, score: { kind: "cp", value: -50 }, line: [reply] });
  assert.match(scoreDropExplanation(before, after), /吃掉你的马并将军/);
  assert.match(scoreDropExplanation(before, after), /落子前，引擎推荐马八进七/);
  const exchange = { ...after, line: [{ ...reply, in_check: false }, { movement: "a0b0", fen: START_FEN, in_check: false, result: "ongoing" }] };
  assert.match(scoreDropExplanation(before, exchange), /己方被吃掉马，对手被吃掉炮/);
  const quiet = { ...after, line: [{ ...reply, movement: "h9g7", fen: afterKnight, in_check: false }] };
  assert.match(scoreDropExplanation(before, quiet), /对手马8进7.*未揭示具体的掉分原因/);
  assert.match(scoreDropExplanation(before, { ...after, score: { kind: "mate", value: -3 } }), /找到了对手的杀棋/);
  assert.equal(scoreDropExplanation(before, { ...after, line: [] }), null);
  assert.equal(scoreDropExplanation(before, { ...after, score: { kind: "cp", value: 21 } }), null);
  assert.equal(scoreDropExplanation({ ...before, turn: "black" }, { ...after, turn: "red" }), null);
  assert.equal(scoreDropExplanation(before, { ...after, game_id: 2 }), null);
});

test("score display keeps centipawns, mate distances, terminal results and missing data distinct", () => {
  assert.equal(scoreView(undefined).text, "—");
  assert.equal(scoreView(analysis()).text, "+0.50");
  assert.equal(scoreView(analysis({ score: { kind: "cp", value: -120 } })).text, "-1.20");
  assert.equal(scoreView(analysis({ score: { kind: "cp", value: 0 } })).text, "0.00");
  assert.equal(scoreView(analysis({ score: { kind: "mate", value: 3 } })).text, "M3");
  assert.equal(scoreView(analysis({ score: { kind: "mate", value: -2 } })).label, "对手有杀棋");
  assert.equal(scoreView(analysis({ result: "black_win", player_side: "black" })).text, "胜");
  assert.equal(scoreView(analysis({ result: "red_win" })).label, "己方执红获胜");
  assert.equal(scoreView(analysis({ result: "black_win", player_side: "black" })).label, "己方执黑获胜");
  assert.equal(scoreView(analysis({ result: "black_win" })).label, "对手获胜");
  assert.equal(scoreView(analysis({ result: "black_win" })).text, "负");
  assert.equal(scoreView(analysis({ result: "draw" })).text, "和");
  assert.ok(scoreView(analysis({ score: { kind: "cp", value: 999999 } })).percent <= 95);
});

test("move explanation uses actual captures and check information without inventing threats", () => {
  const capture = describeMove(START_FEN, "b2b9", { in_check: false, result: "ongoing" });
  assert.equal(capture.tag, "吃子");
  assert.match(capture.text, /红炮吃掉了黑方的马/);
  const knight = describeMove(afterCannon, "h9g7", { in_check: false, result: "ongoing" });
  assert.equal(knight.tag, "出动子力");
  assert.doesNotMatch(knight.text, /将军|吃掉|威胁|保护/);
  const check = describeMove(START_FEN, "b2b9", { in_check: true, result: "ongoing" });
  assert.equal(check.tag, "吃子将军");
  assert.match(check.text, /形成将军/);
  const pawn = describeMove("4k4/9/9/9/9/4P4/9/9/9/4K4 w - - 0 1", "e4e5", { in_check: false, result: "ongoing" });
  assert.equal(pawn.tag, "兵卒过河");
});

test("score comparisons require adjacent positions in the same game and player perspective", () => {
  const before = analysis();
  const after = analysis({ revision: 1, score: { kind: "cp", value: -60 } });
  assert.match(scoreChange(before, after), /下降 1.10 分/);
  assert.equal(scoreChange(before, { ...after, game_id: 2 }), null);
  assert.equal(scoreChange(before, { ...after, revision: 2 }), null);
  assert.equal(scoreChange(before, { ...after, player_side: "black" }), null);
  assert.equal(scoreChange(before, { ...after, score: { kind: "mate", value: 2 } }), null);
});

test("guidance converts PV moves using their own preceding positions and marks forecasts as conditional", () => {
  const state = analysis({ line: [
    { movement: "h2e2", fen: afterCannon, in_check: false, result: "ongoing" },
    { movement: "h9g7", fen: afterKnight, in_check: false, result: "ongoing" },
  ] });
  const guidance = responseGuidance(state);
  assert.match(guidance.forecast, /你走炮二平五后，对手可能以马8进7应对/);
  assert.equal(responseGuidance(analysis()).forecast, "");
  const context = lastMoveContext(analysis({ revision: 1, fen: afterCannon, moves: ["h2e2"], turn: "black" }), state);
  assert.equal(context.label, "炮二平五");
});

test("opponent moves have a variation preview regardless of the evaluation", () => {
  const state = analysis({ revision: 1, turn: "black", player_side: "black", fen: afterCannon, line: [
    { movement: "h9g7", fen: afterKnight, in_check: false, result: "ongoing" },
    { movement: "a3a4", in_check: false, result: "ongoing" },
  ] });
  for (const value of [-150, 0, 150]) {
    assert.equal(hasOpponentMoveVariation({ ...state, score: { kind: "cp", value } }), true);
  }
  assert.equal(hasOpponentMoveVariation({ ...state, player_side: "red" }), false);
  assert.equal(hasOpponentMoveVariation({ ...state, line: [] }), false);
});
