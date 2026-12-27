import type { ManualGame, ManualTree } from "./manual.ts";

const decoder = new TextDecoder("gb18030");
const pieceSlots = "RNBAKABNRCCPPPPPrnbakabnrccppppp";
const copyrightKey = "[(C) Copyright Mr. Dong Shiwei.]";

function text(bytes: Uint8Array) {
  return decoder.decode(bytes).replace(/\0/g, "").trim();
}

function headerText(bytes: Uint8Array, offset: number, maxLength: number) {
  return text(bytes.subarray(offset + 1, offset + 1 + Math.min(bytes[offset], maxLength)));
}

// XQF v11 introduced obfuscation; v12 also permutes the 32 piece slots.
// Format reference: engineXQ scripts/lib/xqfParser.ts (MIT), see THIRD_PARTY_NOTICES.md.
function keys(bytes: Uint8Array, version: number) {
  if (version <= 10) return { position: 0, from: 0, to: 0, comment: 0, stream: new Uint8Array(32) };
  const polynomial = (n: number) => (((n * n * 3 + 9) * 3 + 8) * 2 + 1) * 3 + 8;
  const position = (polynomial(bytes[13]) * bytes[13]) & 255;
  const from = (polynomial(bytes[14]) * position) & 255;
  const to = (polynomial(bytes[15]) * from) & 255;
  const comment = ((bytes[12] * 256 + bytes[13]) % 32000) + 767;
  const stream = Uint8Array.from(copyrightKey, (_, i) => copyrightKey.charCodeAt(i) & ((bytes[12 + i % 4] & bytes[3]) | bytes[8 + i % 4]));
  return { position, from, to, comment, stream };
}

function square(position: number) {
  if (position >= 90) throw new Error("棋谱着法坐标超出棋盘。");
  return String.fromCharCode(97 + Math.floor(position / 10)) + position % 10;
}

export function parseXqf(bytes: Uint8Array, sourceFile: string, chapter = "未分章"): ManualGame {
  if (bytes.length < 1028 || bytes[0] !== 0x58 || bytes[1] !== 0x51) throw new Error("无效的 XQF 文件。");
  const version = bytes[2];
  if (version < 1 || version > 18) throw new Error(`暂不支持 XQF 版本 ${version}。`);
  const key = keys(bytes, version);
  const slots: string[] = Array(90).fill(".");
  for (let i = 0; i < 32; i++) {
    const pieceIndex = version >= 12 ? (i + key.position + 1) % 32 : i;
    const position = (bytes[16 + i] - key.position) & 255;
    if (position >= 90) continue;
    if (slots[position] !== ".") throw new Error("棋谱初始局面存在重叠棋子。");
    slots[position] = pieceSlots[pieceIndex];
  }

  const payload = Uint8Array.from(bytes.subarray(1024));
  for (let i = 0; i < payload.length; i++) payload[i] = (payload[i] - key.stream[i % 32]) & 255;
  const view = new DataView(payload.buffer, payload.byteOffset, payload.byteLength);
  let cursor = 0;
  function readRecord(root = false) {
    if (cursor + 4 > payload.length) throw new Error("XQF 着法数据不完整。");
    const from = (payload[cursor] - 24 - key.from) & 255;
    const to = (payload[cursor + 1] - 32 - key.to) & 255;
    const flags = payload[cursor + 2];
    cursor += 4;
    let comment = "";
    if (version <= 10 || flags & 0x20) {
      if (cursor + 4 > payload.length) throw new Error("XQF 评注数据不完整。");
      const length = view.getUint32(cursor, true) - key.comment;
      cursor += 4;
      if (length < 0 || length > payload.length - cursor) throw new Error("XQF 评注长度无效。");
      comment = text(payload.subarray(cursor, cursor + length));
      cursor += length;
    }
    const node: ManualTree = { movement: root ? "" : square(from) + square(to), comment, children: [] };
    return { node, child: Boolean(flags & (version <= 10 ? 0xf0 : 0x80)), sibling: Boolean(flags & (version <= 10 ? 0x0f : 0x40)) };
  }

  const root = readRecord(true);
  const pending: ManualTree[][] = root.child ? [root.node.children] : [];
  while (pending.length) {
    const siblings = pending.pop()!;
    const record = readRecord();
    siblings.push(record.node);
    if (record.sibling) pending.push(siblings);
    if (record.child) pending.push(record.node.children);
  }
  if (cursor !== payload.length) throw new Error("XQF 变着结构与文件长度不符。");

  const first = root.node.children[0]?.movement;
  const firstPiece = first ? slots[(first.charCodeAt(0) - 97) * 10 + Number(first[1])] : "K";
  if (firstPiece === ".") throw new Error("XQF 起始着法缺少行棋棋子。");
  const ranks = Array.from({ length: 10 }, (_, row) =>
    Array.from({ length: 9 }, (_, col) => slots[col * 10 + 9 - row]).join("").replace(/\.+/g, empty => String(empty.length)),
  );
  const fen = `${ranks.join("/")} ${firstPiece === firstPiece.toUpperCase() ? "w" : "b"} - - 0 1`;
  const filename = sourceFile.split("/").pop()!;
  return {
    chapter, title: headerText(bytes, 0x50, 63) || filename.replace(/\.xqf$/i, ""),
    result: ["*", "1-0", "0-1", "1/2-1/2", "1/2-1/2"][bytes[0x33]] ?? "*",
    fen, tree: root.node, sourceFile, event: headerText(bytes, 0xd0, 63),
    red: headerText(bytes, 0x170, 15), black: headerText(bytes, 0x180, 15),
  };
}
