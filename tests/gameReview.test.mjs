import assert from "node:assert/strict";
import test from "node:test";
import { analyzeGame, matchingPosition, mistake, reviewMarks, showGameReview, topMistakes } from "../src/chess/gameReview.ts";

test("whole-game analysis is available after one study move, at match end and throughout review", () => {
  const opening = { revision: 0, result: "ongoing" };
  const played = { ...opening, revision: 1 };
  assert.equal(showGameReview(opening, false, false), false);
  assert.equal(showGameReview(played, false, false), true);
  assert.equal(showGameReview(played, false, true), false);
  assert.equal(showGameReview(opening, true, false), true);
  assert.equal(showGameReview(played, true, false), true);
  for (const result of ["draw", "red_win", "black_win"]) {
    assert.equal(showGameReview({ ...played, result }, false, true), true);
  }
});

const moves = "h2e2 h9g7 h0g2 i9h9 b2b9 a9b9".split(" ");
const game = { game_id: 7, revision: moves.length, moves, player_side: "red" };
function position(revision, cp, extra = {}) {
  return { ...game, revision, moves: moves.slice(0, revision), turn: revision % 2 ? "black" : "red",
    result: "ongoing", score: { kind: "cp", value: cp }, line: [{ movement: "other" }], ...extra };
}
const mate = value => ({ score: { kind: "mate", value } });
const ignore = () => {};

test("the same loss is charged to the mover regardless of the saved perspective", () => {
  for (const player_side of ["red", "black"]) {
    const sign = player_side === "red" ? 1 : -1;
    const p = (n, cp) => position(n, cp * sign, { player_side });
    assert.equal(mistake(p(0, 0), p(1, -99)), null);
    assert.equal(mistake(p(0, 0), p(1, -100)).side, "red");
    assert.equal(mistake(p(1, -80), p(2, 110)).reason, player_side === "red" ? "己方上升 1.90 分" : "己方下降 1.90 分");
    assert.equal(mistake(p(1, -80), p(2, -210)), null);
    assert.equal(mistake(p(1, 0), p(2, 120)).side, "black");
  }
});

test("forced wins, forced losses and rule outcomes are not treated as centipawns", () => {
  const start = position(0, 170);
  const win = position(0, 0, mate(3));
  assert.equal(mistake(win, position(1, 300)).reason, "己方错失杀棋");
  assert.equal(mistake(win, position(1, 0, mate(6))), null);
  assert.equal(mistake(start, position(1, 0, mate(-3))).reason, "对手有杀棋");
  assert.equal(mistake(position(0, 0, mate(-2)), position(1, 0, mate(-1))), null);
  assert.equal(mistake(position(1, 0), position(2, 0, mate(3))).reason, "己方有杀棋");
  assert.equal(mistake(position(1, -150), position(2, 0, { result: "draw" })).reason, "己方劣势转和");
  const end = result => position(1, 0, { result, score: null });
  assert.equal(mistake(start, end("draw")).reason, "己方优势转和");
  assert.equal(mistake(start, end("red_win")), null);
  assert.equal(mistake(start, end("black_win")).reason, "己方判负");
  assert.equal(mistake(start, end("ongoing")), null);
  assert.equal(mistake(position(1, 0, mate(-2)), position(2, 30)).reason, "对手错失杀棋");
});

test("exclude engine first choices and rank up to three confirmed errors per side", () => {
  assert.equal(mistake(position(0, 500, { line: [{ movement: moves[0] }] }), position(1, 0)), null);
  const list = [100, 500, 250, 800].map((loss, i) => ({ ply: i * 2 + 1, side: "red", loss, priority: 1 }));
  list.push({ ply: 9, side: "red", priority: 2 }, { ply: 2, side: "black", priority: 3 });
  assert.deepEqual(topMistakes(list, "red").map(item => item.ply), [9, 7, 3]);
  assert.equal(topMistakes(list, "black").length, 1);
});

test("review checks both sides of suspected moves, sharing adjacent positions and dropping false positives", async () => {
  const calls = [];
  const regular = new Map([[0, position(0, 22)]]);
  const deep = new Map();
  const result = await analyzeGame(game, regular, deep, async (ply, verify) => {
    calls.push([ply, verify]);
    const values = verify ? [22, 21, 17, 16, 14, -147, -153] : [22, 18, 17, 17, 24, -125, 10];
    return position(ply, values[ply]);
  }, ignore, new AbortController().signal);
  assert.deepEqual(calls.filter(([, verify]) => verify).map(([ply]) => ply), [4, 5, 6]);
  assert.equal(calls.length, 9);
  assert.equal(regular.get(5).score.value, -125);
  assert.equal(deep.get(5).score.value, -147);
  assert.deepEqual(result.map(item => [item.ply, item.loss]), [[5, 161]]);
  assert.deepEqual(reviewMarks(result), { 5: { symbol: "?!", label: "不够准确", reason: "己方下降 1.61 分" } });
});

test("cancel discards late results and resume skips completed positions", async () => {
  const controller = new AbortController();
  const regular = new Map(), deep = new Map();
  const calls = [];
  const search = async ply => {
    calls.push(ply);
    if (ply === 2) controller.abort();
    return position(ply, 0);
  };
  await assert.rejects(analyzeGame(game, regular, deep, search, ignore, controller.signal), { name: "AbortError" });
  assert.deepEqual([...regular.keys()], [0, 1]);
  assert.deepEqual(await analyzeGame(game, regular, deep, search, ignore, new AbortController().signal), []);
  assert.deepEqual(calls, [0, 1, 2, 2, 3, 4, 5, 6]);
});

test("mismatched game, side, history or revision cannot enter review", async () => {
  for (const fields of [{ game_id: 8 }, { player_side: "black" }, { moves: ["a0a1"] }, { revision: 3 }]) {
    assert.equal(matchingPosition(game, position(1, 0, fields), 1), false);
  }
  const search = async ply => position(ply, 0, { game_id: 8 });
  await assert.rejects(analyzeGame(game, new Map(), new Map(), search, ignore, new AbortController().signal), /不匹配/);
});

test("retry after a failed verification only searches unfinished positions", async () => {
  const regular = new Map(), deep = new Map();
  const calls = [], stages = [];
  const signal = new AbortController().signal;
  const search = async (ply, verify) => {
    if (verify) {
      calls.push(ply);
      if (calls.length === 2) throw new Error("搜索中断");
    }
    return position(ply, ply < 5 ? 0 : -170);
  };
  const run = () => analyzeGame(game, regular, deep, search,
    (phase, done, total) => stages.push([phase, done, total]), signal);
  await assert.rejects(run(), /搜索中断/);
  assert.equal(regular.size, 7);
  assert.equal(deep.size, 1);
  assert.equal((await run())[0].ply, 5);
  assert.deepEqual(calls, [4, 5, 5]);
  assert.deepEqual(stages.at(-1), ["复核局面", 2, 2]);
});

test("review grades use confirmed loss boundaries and retain moves outside the top three", () => {
  const items = [99, 100, 199, 200, 299, 300].map((loss, i) =>
    ({ ply: i + 1, priority: 1, side: "red", loss, reason: "普通掉分" }));
  const marks = reviewMarks(items);
  assert.deepEqual(reviewMarks([]), {});
  assert.equal(marks[1], undefined);
  assert.deepEqual(items.slice(1).map(item => marks[item.ply].symbol), ["?!", "?!", "?", "?", "??"]);
  assert.equal(marks[2].label, "不够准确");
  assert.equal(marks[4].label, "失误");
  assert.equal(marks[6].label, "严重失误");
});

test("missed mate, allowing mate and losing by rule are severe even without centipawn loss", () => {
  const before = position(0, 0);
  for (const item of [
    mistake(position(0, 0, mate(3)), position(1, 0)),
    mistake(before, position(1, 0, mate(-2))),
    mistake(before, position(1, 0, { result: "black_win", score: null })),
  ]) {
    assert.deepEqual(reviewMarks([item])[1], { symbol: "??", label: "严重失误", reason: item.reason });
  }
});
