import type { GameSnapshot, Side } from "../types/game";

export const START_FEN = "rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/1C5C1/9/RNBAKABNR w - - 0 1";

export interface BoardPiece {
  square: string;
  side: Side;
  text: string;
}

export type FinishReason = "checkmate" | "stalemate";

function isNewMove(previous: GameSnapshot | null, current: GameSnapshot): previous is GameSnapshot {
  return previous !== null && previous.game_id === current.game_id && previous.revision + 1 === current.revision;
}

export function moveSound(previous: GameSnapshot | null, current: GameSnapshot, direction: "forward" | "undo" = "forward") {
  if (!previous) return null;
  const undo = direction === "undo";
  if (undo ? previous.revision !== current.revision + 1 : !isNewMove(previous, current)) return null;
  const before = undo ? current : previous;
  const after = undo ? previous : current;
  return soundForMove(before.fen, after.moves[after.revision - 1]!);
}

export function soundForMove(fen: string, movement: string) {
  return piecesFromFen(fen).some(piece => piece.square === movement.slice(2)) ? "capture" : "move";
}

export function finishReason(previous: GameSnapshot | null, current: GameSnapshot): FinishReason | null {
  if (!isNewMove(previous, current)) return null;
  return current.reason === "checkmate" || current.reason === "stalemate" ? current.reason : null;
}

export function selectPiece(square: string, selected: string | null, legalMoves: string[]) {
  const movable = legalMoves.some(move => move.slice(0, 2) === square);
  return { selected: movable ? selected === square ? null : square : selected, denied: !movable };
}

const characters: Record<string, string> = {
  r: "車", n: "馬", b: "象", a: "士", k: "將", c: "砲", p: "卒",
  R: "俥", N: "傌", B: "相", A: "仕", K: "帥", C: "炮", P: "兵",
};

export function piecesFromFen(fen: string): BoardPiece[] {
  return fen.split(" ")[0]!.split("/").flatMap((rank, row) => {
    let column = 0;
    const pieces: BoardPiece[] = [];
    for (const character of rank) {
      if (/^[1-9]$/.test(character)) column += Number(character);
      else {
        pieces.push({ square: `${String.fromCharCode(97 + column)}${9 - row}`, side: character === character.toUpperCase() ? "red" : "black", text: characters[character]! });
        column++;
      }
    }
    return pieces;
  });
}

export function replyArrows(moves: string[], side: Side) {
  return moves.map((move, index) => {
    const from = displayPoint(move.slice(0, 2), side);
    const to = displayPoint(move.slice(2), side);
    const angle = Math.atan2(to.y - from.y, to.x - from.x);
    const length = Math.hypot(to.x - from.x, to.y - from.y);
    // Separate overlapping rook and cannon routes along the same file or rank.
    const offset = (index - (moves.length - 1) / 2) * 10;
    return {
      move,
      transform: `translate(${from.x} ${from.y}) rotate(${angle * 180 / Math.PI}) translate(0 ${offset})`,
      path: `M22 -3 H${length - 16} v-5 l14 8 -14 8 v-5 H22 Z`,
      x: to.x - 24 * Math.cos(angle) - offset * Math.sin(angle),
      y: to.y - 24 * Math.sin(angle) + offset * Math.cos(angle),
    };
  });
}

export function displayPoint(square: string, side: Side) {
  const file = square.charCodeAt(0) - 97;
  const rank = Number(square[1]);
  const column = side === "red" ? file : 8 - file;
  const row = side === "red" ? 9 - rank : rank;
  return { column, row, x: 46 + column * 56, y: 58 + row * 55 };
}

export function squareAtPoint(x: number, y: number, side: Side): string | null {
  const column = Math.round((x - 46) / 56);
  const row = Math.round((y - 58) / 55);
  if (column < 0 || column > 8 || row < 0 || row > 9) return null;
  const distance = Math.hypot(x - (46 + column * 56), y - (58 + row * 55));
  if (distance > 26) return null;
  const file = side === "red" ? column : 8 - column;
  const rank = side === "red" ? 9 - row : row;
  return `${String.fromCharCode(97 + file)}${rank}`;
}

export function moveAtPoint(from: string, x: number, y: number, side: Side, legalMoves: string[]): string | null {
  const target = squareAtPoint(x, y, side);
  const movement = target ? from + target : null;
  return movement && legalMoves.includes(movement) ? movement : null;
}
