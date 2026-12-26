import assert from "node:assert/strict";
import test from "node:test";
import { addExercise, checkAnswer, isCorrect, makeExercise, readExercises, recordAttempt, saveExercises } from "../src/chess/practice.ts";

const cp = value => ({ kind: "cp", value });
const mate = value => ({ kind: "mate", value });
const before = {
  game_id: 5, revision: 1, player_side: "red", turn: "black", fen: "start", moves: ["h2e2"],
  legal_moves: ["h9g7", "b9a7", "b9c7"], score: cp(-60),
  line: [{ movement: "h9g7", fen: "best", result: "ongoing" }],
};
const after = { ...before, revision: 2, moves: ["h2e2", "b9a7"], fen: "played", score: cp(170), result: "ongoing" };
const item = makeExercise(before, after, "对局一", "失误");
const alternate = { movement: "b9c7", result: "ongoing", fen: "alternative", score: cp(30) };

test("exercise keeps full history and normalizes both scores for the side that made the mistake", () => {
  assert.equal(item.side, "black");
  assert.deepEqual(item.moves, ["h2e2"]);
  assert.equal(item.fen, "start");
  assert.equal(item.best.score.value, 60);
  assert.equal(item.original.score.value, -170);
  assert.equal(item.original.movement, "b9a7");
  assert.equal(before.score.value, -60);
  for (const invalid of [{ game_id: 1 }, { revision: 3 }, { moves: ["a0a1", "b9a7"] }, { moves: ["h2e2", "h9g7"] }]) {
    assert.throws(() => makeExercise(before, { ...after, ...invalid }, "对局", "失误"));
  }
});

test("verified answers skip search and illegal moves are rejected", async () => {
  const unexpected = () => assert.fail("unexpected engine search");
  assert.equal(await checkAnswer(item, "h9g7", unexpected), item.best);
  assert.equal(await checkAnswer(item, "b9a7", unexpected), item.original);
  assert.equal(isCorrect(item, item.best), true);
  assert.equal(isCorrect(item, item.original), false);
  await assert.rejects(checkAnswer(item, "a0a9", unexpected), /合法/);
});

test("alternatives use the stored history and reject unrelated search responses", async () => {
  const result = { ...alternate, player_side: "black", moves: ["h2e2", "b9c7"] };
  assert.deepEqual(await checkAnswer(item, "b9c7", async (moves, movement) => {
    assert.deepEqual([...moves, movement], result.moves);
    return result;
  }), alternate);
  for (const invalid of [{ player_side: "red" }, { moves: ["a0a1", "b9c7"] }, { moves: after.moves }]) {
    await assert.rejects(checkAnswer(item, "b9c7", async () => ({ ...result, ...invalid })), /不符/);
  }
});

test("allow a 30 cp gap, but distinguish forced wins, losses and terminal draws", () => {
  const accepted = (score, result = "ongoing") => isCorrect(item, { ...alternate, score, result });
  assert.equal(accepted(cp(30)), true);
  assert.equal(accepted(cp(29)), false);
  assert.equal(accepted(cp(120)), true);
  assert.equal(accepted(null, "black_win"), true);
  assert.equal(accepted(null, "red_win"), false);
  assert.equal(accepted(null, "draw"), false);
  assert.equal(accepted(mate(-1)), false);
  assert.throws(() => accepted(null), /评分/);
  const winning = { ...item, best: { ...item.best, score: mate(3) } };
  assert.equal(isCorrect(winning, { ...alternate, score: cp(900) }), false);
  assert.equal(isCorrect(winning, { ...alternate, score: mate(5) }), true);
});

test("duplicate collections retain practice history, independent sources and deletion persist", () => {
  const store = new Map();
  const storage = { getItem: key => store.get(key), setItem: (key, data) => store.set(key, data) };
  const practiced = recordAttempt(recordAttempt(item, false), true);
  assert.equal(practiced.attempts, 2);
  assert.equal(practiced.correct, 1);
  assert.ok(practiced.lastAt);
  assert.equal(practiced.lastCorrect, true);
  assert.equal(item.attempts, 0);
  addExercise(practiced, storage);
  addExercise({ ...item, source: "副本" }, storage);
  assert.deepEqual(readExercises(storage), [practiced]);
  addExercise({ ...item, moves: ["b2e2"] }, storage);
  assert.equal(readExercises(storage).length, 2);
  saveExercises([], storage);
  assert.deepEqual(readExercises(storage), []);
});

test("invalid local records are not silently overwritten", () => {
  const storage = { getItem: () => "{}", setItem: () => assert.fail("unexpected write") };
  assert.throws(() => addExercise(item, storage), /格式/);
});
