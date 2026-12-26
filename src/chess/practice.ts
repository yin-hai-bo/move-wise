import type { EngineScore, GameSnapshot, PositionAnalysis, Side } from "../types/game";

export interface Answer {
  movement: string;
  fen: string;
  score: EngineScore | null;
  result: GameSnapshot["result"];
}

export interface Exercise {
  source: string;
  created: number;
  moves: string[];
  side: Side;
  fen: string;
  legal: string[];
  grade: string;
  original: Answer;
  best: Answer;
  attempts: number;
  correct: number;
  lastAt?: number;
  lastCorrect?: boolean;
}

const key = "movewise.practice.v1";

export function readExercises(storage: Storage = localStorage): Exercise[] {
  const items = JSON.parse(storage.getItem(key) ?? "[]");
  if (!Array.isArray(items)) throw new Error("错题本格式错误。");
  return items;
}

export function saveExercises(items: Exercise[], storage: Storage = localStorage) {
  storage.setItem(key, JSON.stringify(items));
}

export function addExercise(exercise: Exercise, storage: Storage = localStorage) {
  const items = readExercises(storage);
  if (!items.some(item => exerciseKey(item) === exerciseKey(exercise))) saveExercises([exercise, ...items], storage);
}

export function exerciseKey(item: Exercise) {
  return [...item.moves, item.original.movement].join(" ");
}

function perspective(position: PositionAnalysis, side: Side) {
  const score = position.score;
  return score && position.player_side !== side ? { ...score, value: -score.value } : score;
}

export function makeExercise(before: PositionAnalysis, after: PositionAnalysis, source: string, grade: string): Exercise {
  const first = before.line[0];
  const movement = after.moves[before.revision];
  if (!first || !movement || before.game_id !== after.game_id || after.revision !== before.revision + 1 ||
      before.moves.some((move, index) => after.moves[index] !== move) || first.movement === movement ||
      !before.legal_moves.includes(movement) || !before.legal_moves.includes(first.movement)) {
    throw new Error("缺少相符的复核结果，请重新分析。");
  }
  const side = before.turn;
  return {
    source, grade, side, created: Date.now(), moves: before.moves, fen: before.fen, legal: before.legal_moves,
    best: { movement: first.movement, fen: first.fen, result: first.result, score: perspective(before, side) },
    original: { movement, fen: after.fen, result: after.result, score: perspective(after, side) },
    attempts: 0, correct: 0,
  };
}

function value(answer: Answer, side: Side) {
  if (answer.result === "draw") return 0;
  if (answer.result !== "ongoing") return answer.result === `${side}_win` ? Infinity : -Infinity;
  if (!answer.score) throw new Error("没有可用评分，请重试。");
  return answer.score.kind === "cp" ? answer.score.value : answer.score.value > 0 ? Infinity : -Infinity;
}

export function isCorrect(item: Exercise, answer: Answer) {
  if (answer.movement === item.best.movement) return true;
  if (answer.movement === item.original.movement) return false;
  const best = value(item.best, item.side);
  const played = value(answer, item.side);
  return played >= best || (Number.isFinite(best) && best - played <= 30);
}

export async function checkAnswer(item: Exercise, movement: string,
  evaluate: (moves: string[], movement: string) => Promise<PositionAnalysis>): Promise<Answer> {
  if (!item.legal.includes(movement)) throw new Error("请走到合法位置。");
  if (movement === item.original.movement) return item.original;
  if (movement === item.best.movement) return item.best;
  const result = await evaluate(item.moves, movement);
  if (result.moves.length !== item.moves.length + 1 || item.moves.some((move, i) => result.moves[i] !== move) ||
      result.moves[item.moves.length] !== movement || result.player_side !== item.side) throw new Error("评分与当前题目不符。");
  return { movement, fen: result.fen, score: result.score, result: result.result };
}

export function recordAttempt(item: Exercise, correct: boolean): Exercise {
  return { ...item, attempts: item.attempts + 1, correct: item.correct + Number(correct), lastAt: Date.now(), lastCorrect: correct };
}
