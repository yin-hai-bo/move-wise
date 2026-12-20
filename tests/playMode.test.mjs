import assert from "node:assert/strict";
import test from "node:test";
import { computerAction, undoSteps } from "../src/chess/playMode.ts";

const opening = { player_side: "black", turn: "red", result: "ongoing", revision: 0 };
const waiting = { player_side: "red", turn: "black", result: "ongoing", revision: 1 };

test("switching while waiting for a reply changes who chooses the move", () => {
  assert.equal(computerAction(waiting, false), "choices");
  assert.equal(computerAction(waiting, true), "move");
  assert.equal(computerAction({ ...opening, revision: 2 }, true), "move");
});

test("the computer opens for black players, but study undo allows a different opening", () => {
  assert.equal(computerAction(opening, false), "move");
  assert.equal(computerAction(opening, true), "move");
  assert.equal(computerAction(opening, false, true), "choices");
});

test("neither mode plays for the user or after a result", () => {
  for (const match of [false, true]) {
    assert.equal(computerAction({ ...waiting, turn: "red", revision: 2 }, match), null);
    for (const result of ["red_win", "black_win", "draw"]) {
      assert.equal(computerAction({ ...waiting, result }, match), null);
    }
  }
});

test("match undo returns to the player's last decision, study undo removes one ply", () => {
  const first = { ...opening, turn: "black", revision: 1 };
  assert.equal(undoSteps(opening, true), 0);
  assert.equal(undoSteps(first, true), 0);
  assert.equal(undoSteps(first, false), 1);
  assert.equal(undoSteps(waiting, true), 1);
  assert.equal(undoSteps({ ...waiting, result: "red_win" }, true), 1);
  assert.equal(undoSteps({ ...first, revision: 3 }, true), 2);
  const replied = { ...waiting, turn: "red", revision: 2 };
  assert.equal(undoSteps(replied, true), 2);
  assert.equal(undoSteps(replied, false), 1);
});
