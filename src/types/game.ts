export type Side = "red" | "black";
export type Difficulty = "入门" | "进阶" | "挑战";

export interface GameOptions {
  side: Side;
  difficulty: Difficulty;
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
