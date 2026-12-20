import assert from "node:assert/strict";
import test from "node:test";
import { replyArrows, displayPoint, finishReason, moveAtPoint, moveSound, piecesFromFen, selectPiece, squareAtPoint, START_FEN } from "../src/chess/board.ts";

test("reply arrows keep button order, separate shared routes and rotate with the board", () => {
  const moves = ["a0a1", "a0a2", "b0c2"];
  const red = replyArrows(moves, "red");
  const black = replyArrows(moves, "black");
  assert.deepEqual(red.map(arrow => arrow.move), moves);
  assert.notEqual(red[0].x, red[1].x);
  red.forEach((arrow, i) => {
    assert.equal(Math.round(arrow.x + black[i].x), 540);
    assert.equal(Math.round(arrow.y + black[i].y), 611);
  });
  assert.equal(replyArrows(["a0a1"], "red")[0].x, 46);
  assert.deepEqual(replyArrows([], "red"), []);
});

test("undo replays the original move sound despite a new game ID, unlike loading a different game", () => {
  const restored = { game_id: 2, revision: 0, fen: START_FEN };
  const played = { game_id: 1, revision: 1, moves: ["h2e2"] };
  assert.equal(moveSound(played, restored, "undo"), "move");
  assert.equal(moveSound({ ...played, moves: ["h2h9"] }, restored, "undo"), "capture");
  assert.equal(moveSound(played, restored), null);
  assert.equal(moveSound(played, played, "undo"), null);
});

test("only new moves sound, with captures detected on the previous board", () => {
  const before = { game_id: 1, revision: 0, fen: START_FEN };
  const after = { game_id: 1, revision: 1, moves: ["h2e2"] };
  assert.equal(moveSound(before, after), "move");
  assert.equal(moveSound(before, { ...after, moves: ["h2h9"] }), "capture");
  assert.equal(moveSound({ ...before, revision: 1 }, { ...after, revision: 2, moves: ["h2e2", "b7b0"] }), "capture");
  assert.equal(moveSound(null, after), null);
  assert.equal(moveSound(after, before), null);
  assert.equal(moveSound(after, after), null);
  assert.equal(moveSound(before, { ...after, game_id: 2 }), null);
});

test("only a new checkmate or stalemate triggers the corresponding board effect", () => {
  const before = { game_id: 1, revision: 14 };
  for (const reason of ["checkmate", "stalemate"]) {
    const end = { game_id: 1, revision: 15, reason, in_check: reason === "checkmate" };
    assert.equal(finishReason(before, end), reason);
    assert.equal(finishReason(null, end), null);
    assert.equal(finishReason(end, end), null);
    assert.equal(finishReason(before, { ...end, game_id: 2 }), null);
    assert.equal(finishReason(before, { ...end, revision: 13 }), null);
  }
  for (const reason of ["none", "rule"]) {
    assert.equal(finishReason(before, { ...before, revision: 15, reason, in_check: true }), null);
  }
});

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

test("only pieces with an engine-approved move can be picked up", () => {
  const legalMoves = ["c2c3", "c2e2", "b0a2", "c2e0"];
  assert.deepEqual(selectPiece("c2", null, legalMoves), { selected: "c2", denied: false });
  assert.deepEqual(selectPiece("c2", "c2", legalMoves), { selected: null, denied: false });
  assert.deepEqual(selectPiece("b0", "c2", legalMoves), { selected: "b0", denied: false });
  // A square appearing only as a destination does not give its occupant mobility.
  assert.deepEqual(selectPiece("e0", null, legalMoves), { selected: null, denied: true });
});

test("an immobile piece leaves the existing selection untouched", () => {
  assert.deepEqual(selectPiece("e0", "c2", ["c2c3"]), { selected: "c2", denied: true });
  assert.deepEqual(selectPiece("c2", null, []), { selected: null, denied: true });
});

test("drag drops use the engine's legal moves in either board orientation", () => {
  for (const side of ["red", "black"]) {
    const target = displayPoint("a2", side);
    assert.equal(moveAtPoint("b0", target.x + 3, target.y - 4, side, ["b0a2"]), "b0a2");
    assert.equal(moveAtPoint("b0", target.x, target.y, side, []), null);
    const capture = displayPoint("b9", side);
    assert.equal(moveAtPoint("b2", capture.x, capture.y, side, ["b2b9"]), "b2b9");
  }
});

test("drops outside the board, between intersections, or back on the source do not move", () => {
  const legalMoves = ["b0a2"];
  const origin = displayPoint("b0", "red");
  assert.equal(moveAtPoint("b0", -100, 800, "red", legalMoves), null);
  assert.equal(moveAtPoint("b0", 74, 58, "red", legalMoves), null);
  assert.equal(moveAtPoint("b0", origin.x, origin.y, "red", legalMoves), null);
});
