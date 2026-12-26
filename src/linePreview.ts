import { piecesFromFen } from "./chess/board.ts";
import { chineseMove } from "./chess/notation.ts";
import { scoreText } from "./chess/commentary.ts";
import type { AnalysisStep, PositionAnalysis } from "./types/game";

export type Branch = "played" | "recommended";

export interface LinePreview {
  step: number;
  moves: string[];
  comparison?: {
    ply: number;
    branch: Branch;
    played: string;
    recommended: string;
    hints: string[];
  };
}

export const linePreviewWindow = "line-preview";
export const linePreviewEvents = {
  update: "line-preview-update",
  ready: "line-preview-ready",
  advance: "line-preview-advance",
  close: "line-preview-close",
  select: "line-preview-select",
};

function variation(fen: string, frames: AnalysisStep[], evaluation: PositionAnalysis) {
  const hints: string[] = [];
  let captured = false;
  let checked = false;
  const moves = frames.map((frame, index) => {
    const label = chineseMove(fen, frame.movement);
    const tags: string[] = [];
    if (!captured) {
      const target = piecesFromFen(fen).find(piece => piece.square === frame.movement.slice(2));
      if (target) {
        tags.push(`吃${target.text}`);
        captured = true;
      }
    }
    if (!checked && frame.in_check) {
      tags.push("将军");
      checked = true;
    }
    if (frame.result !== "ongoing") {
      tags.push(frame.result === "draw" ? "和棋" : frame.result === "red_win" ? "红胜" : "黑胜");
    } else if (index === 0 && evaluation.score?.kind === "mate") {
      tags.push(evaluation.score.value > 0 ? "己方有杀棋" : "对手有杀棋");
    }
    hints.push(tags.join(" · "));
    fen = frame.fen;
    return label;
  });
  const score = evaluation.result === "ongoing" && evaluation.score ? scoreText(evaluation.score) : "";
  return { frames, moves, hints, caption: [moves[0], score].filter(Boolean).join(" ") };
}

export function compareLines(before: PositionAnalysis, after: PositionAnalysis) {
  const movement = after.moves[after.revision - 1];
  if (before.game_id !== after.game_id || before.player_side !== after.player_side ||
      before.revision + 1 !== after.revision || before.moves.some((move, i) => after.moves[i] !== move) ||
      before.result !== "ongoing" || !movement ||
      !before.line.length || before.line[0].movement === movement ||
      (after.result === "ongoing" && !after.line.length)) return null;
  const first = { movement, fen: after.fen, in_check: after.in_check, result: after.result };
  return {
    before,
    ply: after.revision,
    played: variation(before.fen, after.result === "ongoing" ? [first, ...after.line.slice(0, 4)] : [first], after),
    recommended: variation(before.fen, before.line, before),
  };
}
