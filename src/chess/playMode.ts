import type { GameSnapshot } from "../types/game";

type Position = Pick<GameSnapshot, "turn" | "player_side" | "result" | "revision">;

export function computerAction(position: Position, match: boolean, afterUndo = false) {
  if (position.result !== "ongoing" || position.turn === position.player_side) return null;
  return match || (position.revision === 0 && !afterUndo) ? "move" : "choices";
}

export function undoSteps(position: Position, match: boolean) {
  const count = match && position.turn === position.player_side ? 2 : 1;
  return position.revision >= count ? count : 0;
}
