import { piecesFromFen } from "./board.ts";

const chineseNumbers = "一二三四五六七八九";
const names: Record<string, string> = { 俥: "车", 車: "车", 傌: "马", 馬: "马", 砲: "炮", 將: "将", 帥: "帅" };

// 使用走棋前的局面识别棋子、路数和同路子顺序，不依赖棋盘显示方向。
// 记录规则：https://cnchess.net/rules/ChapterTwoSection7.html
export function chineseMove(fenBefore: string, movement: string): string {
  if (!/^[a-i][0-9][a-i][0-9]$/.test(movement)) throw new Error("无效着法坐标");
  const pieces = piecesFromFen(fenBefore);
  const from = movement.slice(0, 2);
  const to = movement.slice(2);
  const piece = pieces.find(piece => piece.square === from);
  if (!piece || from === to) throw new Error("无法识别行棋棋子");
  const red = piece.side === "red";
  const number = (value: number) => red ? chineseNumbers[value - 1] : String(value);
  const file = (square: string) => number(red ? 106 - square.charCodeAt(0) : square.charCodeAt(0) - 96);
  const name = names[piece.text] ?? piece.text;
  const sameKind = pieces.filter(other => other.side === piece.side && other.text === piece.text);
  const sameFile = sameKind.filter(other => other.square[0] === from[0])
    .sort((a, b) => red ? Number(b.square[1]) - Number(a.square[1]) : Number(a.square[1]) - Number(b.square[1]));
  let prefix = name + file(from);
  if (sameFile.length > 1) {
    const index = sameFile.findIndex(other => other.square === from);
    const order = index === 0 ? "前" : index === sameFile.length - 1 ? "后" : sameFile.length === 3 ? "中" : chineseNumbers[index];
    // 多路叠兵时，以路数替代“兵/卒”，例如“前七进一”，避免重名。
    const stackedFiles = new Set(sameKind.filter(other => sameKind.some(peer => peer !== other && peer.square[0] === other.square[0])).map(other => other.square[0]));
    prefix = order + ((name === "兵" || name === "卒") && stackedFiles.size > 1 ? file(from) : name);
  }
  const rankChange = Number(to[1]) - Number(from[1]);
  if (rankChange === 0) return prefix + "平" + file(to);
  const direction = (red ? rankChange > 0 : rankChange < 0) ? "进" : "退";
  const destination = from[0] !== to[0] ? file(to) : number(Math.abs(rankChange));
  return prefix + direction + destination;
}
