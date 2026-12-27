import assert from "node:assert/strict";
import test from "node:test";
import games from "../src/data/meihuapu.json" with { type: "json" };
import { START_FEN, piecesFromFen } from "../src/chess/board.ts";
import { chooseVariation, mainLine, manualMoveSound, parseManual } from "../src/chess/manual.ts";

function manual(moves, fen = "") {
  return { title: "测试", chapter: "测试", result: "*", fen, moves };
}

test("manual comments and nested variations belong to their own move and position", () => {
  const root = parseManual(manual("{开局} h2e2 {中炮} (b2e2 h9g7 (b9c7 {另一应手})) h9g7 h0g2"));
  assert.equal(root.fen, START_FEN);
  assert.equal(root.comment, "开局");
  assert.deepEqual(root.children.map(move => move.movement), ["h2e2", "b2e2"]);
  assert.equal(root.children[0].notation, "炮二平五");
  assert.equal(root.children[0].comment, "中炮");
  const alternative = root.children[1];
  assert.equal(alternative.comment, "");
  assert.deepEqual(alternative.children.map(move => move.movement), ["h9g7", "b9c7"]);
  assert.equal(alternative.children[1].comment, "另一应手");
  assert.equal(piecesFromFen(alternative.fen).find(piece => piece.square === "h2").side, "red");
  assert.equal(piecesFromFen(alternative.fen).some(piece => piece.square === "b2"), false);
  assert.equal(alternative.fen.split(" ")[1], "b");
  assert.equal(alternative.children[1].fen.split(" ")[1], "w");
});

test("selecting a variation preserves the prefix and follows the chosen main continuation", () => {
  const root = parseManual(manual("h2e2 h9g7 (b9c7 h0g2) b0c2"));
  const primary = mainLine(root);
  const alternative = primary[1].children[1];
  const chosen = chooseVariation(primary, 1, alternative);
  assert.deepEqual(primary.map(node => node.movement), ["", "h2e2", "h9g7", "b0c2"]);
  assert.deepEqual(chosen.map(node => node.movement), ["", "h2e2", "b9c7", "h0g2"]);
  assert.equal(chosen[1], primary[1]);
  assert.throws(() => chooseVariation(primary, 0, alternative), /无效/);
});

test("recorded captures change only the corresponding squares and support a specified starting position", () => {
  const root = parseManual(manual("h2h9", START_FEN));
  const after = root.children[0].fen;
  assert.equal(piecesFromFen(after).length, 31);
  assert.equal(piecesFromFen(after).find(piece => piece.square === "h9").side, "red");
  assert.equal(piecesFromFen(after).some(piece => piece.square === "h2"), false);
  assert.equal(after.split(" ")[4], "0");
});

test("manual playback sounds distinguish adjacent moves, captures, undo and variations", () => {
  const root = parseManual(manual("h2e2 (h2h9) h9g7"));
  const [move, capture] = root.children;
  assert.equal(manualMoveSound(root, move), "move");
  assert.equal(manualMoveSound(move, root), "move");
  assert.equal(manualMoveSound(root, capture), "capture");
  assert.equal(manualMoveSound(capture, root), "capture");
  assert.equal(manualMoveSound(undefined, root), null);
  assert.equal(manualMoveSound(root, root), null);
  assert.equal(manualMoveSound(root, move.children[0]), null);
  assert.equal(manualMoveSound(move, capture), null);
});

test("invalid moves and unbalanced variations are rejected", () => {
  for (const moves of ["j0a0", "h2h2", "e2e3", "h9g7", "h2h0", "h2e2 (b2e2", "h2e2 )", "(h2e2)"])
    assert.throws(() => parseManual(manual(moves)));
});

test("all 31 Meihuapu games retain the researched 8,941 nodes and 464 alternative moves", () => {
  assert.equal(games.length, 31);
  assert.equal(new Set(games.map(game => game.chapter)).size, 6);
  let nodes = 0;
  let alternatives = 0;
  function visit(node) {
    nodes += Number(Boolean(node.movement));
    alternatives += Math.max(0, node.children.length - 1);
    assert.equal(node.comment, "");
    for (const child of node.children) {
      assert.ok(child.notation);
      assert.notEqual(child.fen.split(" ")[1], node.fen.split(" ")[1]);
      visit(child);
    }
  }
  for (const game of games) {
    const root = parseManual(game);
    assert.ok(mainLine(root).length > 1);
    visit(root);
  }
  assert.equal(nodes, 8941);
  assert.equal(alternatives, 464);
});
