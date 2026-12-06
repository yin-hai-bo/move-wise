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

export type EngineScore = { kind: "cp" | "mate"; value: number };

export interface ReplyCandidate extends AnalysisStep {
  score: EngineScore;
  depth: number;
  nodes: number;
}

export interface EngineReplies {
  game_id: number;
  revision: number;
  choices: ReplyCandidate[];
}

export interface AnalysisStep {
  movement: string;
  fen: string;
  in_check: boolean;
  result: GameSnapshot["result"];
}

export interface PositionAnalysis extends GameSnapshot {
  score: EngineScore | null;
  depth: number;
  nodes: number;
  line: AnalysisStep[];
}

export interface BoardPreview {
  readOnly?: boolean;
  fen: string;
  side: Side;
  lastMove?: string;
  arrow?: string;
  marks?: string[];
  label?: string;
}
