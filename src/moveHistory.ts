import type { ReviewMarks } from "./chess/gameReview";

export interface MoveHistory {
  gameId: number | null;
  moves: string[];
  marks: ReviewMarks;
  selectedPly: number | null;
}

export const moveHistoryWindow = "move-history";
export const moveHistoryEvents = {
  update: "move-history-update",
  ready: "move-history-ready",
  review: "move-history-review",
  close: "move-history-close",
};
