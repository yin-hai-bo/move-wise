export type Side = "red" | "black";

export interface GameOptions {
  side: Side;
  difficulty: string;
}

export interface GameSnapshot {
  game_id: number;
  revision: number;
  player_side: Side;
  moves: string[];
  fen: string;
  turn: Side;
  in_check: boolean;
  result: "ongoing" | "red_win" | "black_win" | "draw";
  reason: string;
  applied_moves: number;
  legal_moves: string[];
}
