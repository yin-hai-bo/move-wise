export interface MoveHistory {
  gameId: number | null;
  moves: string[];
  selectedPly: number | null;
}

export const moveHistoryWindow = "move-history";
export const moveHistoryEvents = {
  update: "move-history-update",
  ready: "move-history-ready",
  review: "move-history-review",
  close: "move-history-close",
};
