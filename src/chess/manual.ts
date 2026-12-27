import { soundForMove, START_FEN } from "./board.ts";
import { chineseMove } from "./notation.ts";

interface ManualMetadata {
  chapter: string;
  title: string;
  result: string;
  fen: string;
  sourceFile?: string;
  event?: string;
  red?: string;
  black?: string;
}

export interface ManualTree {
  movement: string;
  comment: string;
  children: ManualTree[];
}

export type ManualGame = ManualMetadata & ({ moves: string; tree?: never } | { tree: ManualTree; moves?: never });

export interface ManualNode {
  fen: string;
  movement: string;
  notation: string;
  comment: string;
  children: ManualNode[];
}

function advanceFen(fen: string, movement: string): string {
  const [position, turn, , , halfmove = "0", fullmove = "1"] = fen.split(" ");
  const ranks = position.split("/").map(rank => rank.replace(/[1-9]/g, n => ".".repeat(Number(n))).split(""));
  const from = movement.slice(0, 2);
  const to = movement.slice(2);
  const file = (square: string) => square.charCodeAt(0) - 97;
  const row = (square: string) => 9 - Number(square[1]);
  const piece = ranks[row(from)][file(from)];
  const target = ranks[row(to)][file(to)];
  const red = (value: string) => value === value.toUpperCase();
  if (piece === "." || red(piece) !== (turn === "w") || (target !== "." && red(piece) === red(target))) {
    throw new Error(`棋谱着法与局面不符：${movement}`);
  }
  ranks[row(from)][file(from)] = ".";
  ranks[row(to)][file(to)] = piece;
  const board = ranks.map(rank => rank.join("").replace(/\.+/g, empty => String(empty.length))).join("/");
  const clock = target !== "." || piece.toLowerCase() === "p" ? 0 : Number(halfmove) + 1;
  return `${board} ${turn === "w" ? "b" : "w"} - - ${clock} ${Number(fullmove) + Number(turn === "b")}`;
}

function addMove(parent: ManualNode, movement: string, comment = ""): ManualNode {
  if (!/^[a-i][0-9][a-i][0-9]$/.test(movement) || movement.slice(0, 2) === movement.slice(2)) throw new Error(`无效棋谱着法：${movement}`);
  const node: ManualNode = {
    fen: advanceFen(parent.fen, movement), movement, notation: chineseMove(parent.fen, movement), comment, children: [],
  };
  parent.children.push(node);
  return node;
}

// 括号中的变着从括号前一着的落子前局面开始。
export function parseManual(game: ManualGame): ManualNode {
  const root: ManualNode = { fen: game.fen || START_FEN, movement: "", notation: "起始局面", comment: "", children: [] };
  if (game.tree) {
    root.comment = game.tree.comment;
    const pending = [{ parent: root, children: game.tree.children }];
    while (pending.length) {
      const { parent, children } = pending.pop()!;
      for (const child of children) {
        pending.push({ parent: addMove(parent, child.movement, child.comment), children: child.children });
      }
    }
    return root;
  }
  const tokens = game.moves.match(/\{[^}]*\}|[()]|[^\s(){}]+/g) ?? [];
  let index = 0;

  function readLine(start: ManualNode, variation: boolean) {
    let parent = start;
    let previous = start;
    while (index < tokens.length) {
      const token = tokens[index++];
      if (token === ")") {
        if (!variation) throw new Error("棋谱变着括号不匹配");
        return;
      }
      if (token === "(") {
        if (parent === start) throw new Error("棋谱变着缺少主着");
        readLine(previous, true);
      } else if (token.startsWith("{")) {
        parent.comment += (parent.comment ? "\n" : "") + token.slice(1, -1).trim();
      } else {
        previous = parent;
        parent = addMove(parent, token);
      }
    }
    if (variation) throw new Error("棋谱变着括号不匹配");
  }

  readLine(root, false);
  return root;
}

export function mainLine(root: ManualNode): ManualNode[] {
  const line = [root];
  let node = root;
  while (node.children.length) {
    node = node.children[0];
    line.push(node);
  }
  return line;
}

export function chooseVariation(line: ManualNode[], step: number, child: ManualNode): ManualNode[] {
  if (!line[step]?.children.includes(child)) throw new Error("无效棋谱变着");
  return [...line.slice(0, step + 1), ...mainLine(child)];
}

export function manualMoveSound(previous?: ManualNode, current?: ManualNode) {
  if (!previous || !current) return null;
  if (previous.children.includes(current)) return soundForMove(previous.fen, current.movement);
  if (current.children.includes(previous)) return soundForMove(current.fen, previous.movement);
  return null;
}
