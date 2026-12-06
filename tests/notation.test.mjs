import assert from "node:assert/strict";
import test from "node:test";
import { chineseMove } from "../src/chess/notation.ts";
import { START_FEN } from "../src/chess/board.ts";

function fen(pieces) {
  const rows = Array.from({ length: 10 }, () => Array(9).fill(""));
  for (const [square, piece] of Object.entries(pieces)) rows[9 - Number(square[1])][square.charCodeAt(0) - 97] = piece;
  return rows.map(row => {
    let empty = 0;
    let result = "";
    for (const piece of row) {
      if (!piece) empty++;
      else { if (empty) result += empty; empty = 0; result += piece; }
    }
    return result + (empty || "");
  }).join("/") + " w - - 0 1";
}

test("opening moves use Chinese notation and each side's own file numbering", () => {
  for (const [move, label] of [
    ["h2e2", "炮二平五"], ["h9g7", "马8进7"], ["b0c2", "马八进七"], ["b9c7", "马2进3"],
    ["a0a1", "车九进一"], ["i9i8", "车9进1"], ["c0e2", "相七进五"], ["c9e7", "象3进5"],
    ["d0e1", "仕六进五"], ["d9e8", "士4进5"], ["e0e1", "帅五进一"], ["e9e8", "将5进1"],
    ["a3a4", "兵九进一"], ["a6a5", "卒1进1"],
  ]) assert.equal(chineseMove(START_FEN, move), label, move);
});

test("straight retreats count ranks while diagonal retreats name the destination file", () => {
  const position = fen({ a4: "R", i5: "r", c2: "N", g7: "n", e4: "P", e5: "p" });
  assert.equal(chineseMove(position, "a4a1"), "车九退三");
  assert.equal(chineseMove(position, "i5i8"), "车9退3");
  assert.equal(chineseMove(position, "c2b0"), "马七退八");
  assert.equal(chineseMove(position, "g7h9"), "马7退8");
  assert.equal(chineseMove(position, "e4d4"), "兵五平六");
  assert.equal(chineseMove(position, "e5f5"), "卒5平6");
});

test("front and rear are relative to the moving side, using the position before the move", () => {
  const position = fen({ a1: "R", a5: "R", i8: "r", i4: "r", a8: "n" });
  assert.equal(chineseMove(position, "a5b5"), "前车平八");
  assert.equal(chineseMove(position, "a1a2"), "后车进一");
  assert.equal(chineseMove(position, "i4h4"), "前车平8");
  assert.equal(chineseMove(position, "i8i7"), "后车进1");
  assert.equal(chineseMove(fen({ a5: "R", a8: "r" }), "a5a8"), "车九进三");
});

test("stacked pawns use front, middle, rear and ordinal prefixes without ambiguity", () => {
  const three = fen({ e5: "P", e6: "P", e7: "P" });
  assert.equal(chineseMove(three, "e7e8"), "前兵进一");
  assert.equal(chineseMove(three, "e6d6"), "中兵平六");
  assert.equal(chineseMove(three, "e5d5"), "后兵平六");
  const five = fen({ e5: "P", e6: "P", e7: "P", e8: "P", e9: "P" });
  assert.equal(chineseMove(five, "e8d8"), "二兵平六");
  assert.equal(chineseMove(five, "e7d7"), "三兵平六");
  assert.equal(chineseMove(five, "e6d6"), "四兵平六");
  const twoFiles = fen({ c6: "P", c7: "P", e6: "P", e7: "P", g2: "p", g3: "p", c2: "p", c3: "p" });
  assert.equal(chineseMove(twoFiles, "c7c8"), "前七进一");
  assert.equal(chineseMove(twoFiles, "e7e8"), "前五进一");
  assert.equal(chineseMove(twoFiles, "g2g1"), "前7进1");
  assert.equal(chineseMove(twoFiles, "c3c4"), "后3退1");
});

test("the same piece is named from its new file on subsequent moves", () => {
  assert.equal(chineseMove(START_FEN, "h2e2"), "炮二平五");
  const after = "rnbakab1r/9/1c4nc1/p1p1p1p1p/9/9/P1P1P1P1P/1C2C4/9/RNBAKABNR w - - 2 2";
  assert.equal(chineseMove(after, "e2d2"), "炮五平六");
  assert.throws(() => chineseMove(after, "h2e2"), /棋子/);
  assert.throws(() => chineseMove(after, "h9->g7"), /坐标/);
  assert.throws(() => chineseMove(after, "e2e2"), /棋子/);
});
