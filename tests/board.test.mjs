import assert from "node:assert/strict";
import test from "node:test";
import { displayPoint, piecesFromFen, squareAtPoint, START_FEN } from "../src/chess/board.ts";

test("standard FEN renders all pieces with the correct sides and squares", () => {
  const pieces = piecesFromFen(START_FEN);
  assert.equal(pieces.length, 32);
  assert.equal(pieces.filter(piece => piece.side === "red").length, 16);
  assert.deepEqual(pieces.find(piece => piece.square === "e0"), { square: "e0", side: "red", text: "帥" });
  assert.deepEqual(pieces.find(piece => piece.square === "e9"), { square: "e9", side: "black", text: "將" });
});

test("all intersections round-trip through red and black display coordinates", () => {
  for (const side of ["red", "black"]) {
    for (const file of "abcdefghi") {
      for (let rank = 0; rank < 10; rank++) {
        const square = `${file}${rank}`;
        const point = displayPoint(square, side);
        assert.equal(squareAtPoint(point.x, point.y, side), square);
      }
    }
  }
  assert.equal(displayPoint("e0", "red").row, 9);
  assert.equal(displayPoint("e9", "black").row, 9);
  assert.equal(displayPoint("a0", "black").column, 8);
});

test("clicks outside the board and between intersections are ignored", () => {
  assert.equal(squareAtPoint(0, 0, "red"), null);
  assert.equal(squareAtPoint(540, 600, "black"), null);
  assert.equal(squareAtPoint(74, 58, "red"), null);
  assert.equal(squareAtPoint(46, 85.5, "red"), null);
  assert.equal(squareAtPoint(50, 60, "red"), "a9");
});

test("FEN snapshots reflect movement and captured pieces", () => {
  const afterMove = "rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/NC5C1/9/R1BAKABNR b - - 1 1";
  const pieces = piecesFromFen(afterMove);
  assert.equal(pieces.find(piece => piece.square === "b0"), undefined);
  assert.equal(pieces.find(piece => piece.square === "a2").text, "傌");
  const afterCapture = "r1bakabnr/9/1C5c1/p1p1p1p1p/9/9/P1P1P1P1P/7C1/9/RNBAKABNR b - - 0 1";
  const captured = piecesFromFen(afterCapture);
  assert.equal(captured.filter(piece => piece.square === "b7").length, 1);
  assert.equal(captured.find(piece => piece.square === "b7").side, "red");
});
