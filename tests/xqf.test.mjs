import assert from "node:assert/strict";
import test from "node:test";
import { START_FEN, piecesFromFen } from "../src/chess/board.ts";
import { parseManual } from "../src/chess/manual.ts";
import { parseXqf } from "../src/chess/xqf.ts";
import { mergeManualBook, readXqfFiles } from "../src/chess/manualLibrary.ts";

const standard = [0, 10, 20, 30, 40, 50, 60, 70, 80, 12, 72, 3, 23, 43, 63, 83,
  9, 19, 29, 39, 49, 59, 69, 79, 89, 17, 77, 6, 26, 46, 66, 86];
const chinese = Buffer.from("d6d0c5da", "hex"); // 中炮（GB18030）

function fixture(version, records, positions = standard) {
  const header = Buffer.alloc(1024);
  header.write("XQ");
  header[2] = version;
  header[0x33] = 1;
  header[0x50] = chinese.length;
  chinese.copy(header, 0x51);
  const polynomial = n => 54 * n * n + 221;
  let position = 0, from = 0, to = 0, remark = 0;
  const stream = Buffer.alloc(32);
  if (version > 10) {
    header[3] = 0xff;
    header.set([0x10, 0x20, 0x40, 0x80, 0x2b, 0x5d, 0x43, 0x35], 8);
    position = (polynomial(header[13]) * header[13]) & 255;
    from = (polynomial(header[14]) * position) & 255;
    to = (polynomial(header[15]) * from) & 255;
    remark = (header[12] * 256 + header[13]) % 32000 + 767;
    const copyright = "[(C) Copyright Mr. Dong Shiwei.]";
    for (let i = 0; i < 32; i++) stream[i] = copyright.charCodeAt(i) & (header[12 + i % 4] | header[8 + i % 4]);
  }
  for (let i = 0; i < 32; i++) {
    const slot = version >= 12 ? (i + position + 1) % 32 : i;
    header[16 + i] = (positions[slot] + position) & 255;
  }
  const coordinate = s => (s.charCodeAt(0) - 97) * 10 + Number(s[1]);
  const parts = records.map(({ move = "", child, sibling, comment = Buffer.alloc(0) }) => {
    const flags = (child ? 0x80 : 0) | (sibling ? version <= 10 ? 0x01 : 0x40 : 0) | (version > 10 && comment.length ? 0x20 : 0);
    const data = Buffer.alloc(4);
    data[0] = ((move ? coordinate(move.slice(0, 2)) : 0) + 24 + from) & 255;
    data[1] = ((move ? coordinate(move.slice(2)) : 0) + 32 + to) & 255;
    data[2] = flags;
    if (version > 10 && !comment.length) return data;
    const length = Buffer.alloc(4);
    length.writeUInt32LE(comment.length + remark);
    return Buffer.concat([data, length, comment]);
  });
  const payload = Buffer.concat(parts);
  for (let i = 0; i < payload.length; i++) payload[i] = (payload[i] + stream[i % 32]) & 255;
  return Buffer.concat([header, payload]);
}

const branching = [
  { child: true, comment: chinese },
  { move: "h2e2", child: true, sibling: true, comment: Buffer.from("{main}\r\nfirst") },
  { move: "h9g7", sibling: true },
  { move: "b9c7", comment: chinese },
  { move: "b2e2", comment: Buffer.from("alternative") },
];

for (const version of [1, 10, 11, 12, 18]) {
  test(`XQF v${version} preserves starting position, GB18030 notes and nested variations`, () => {
    const game = parseXqf(fixture(version, branching), "chapter/1.XQF", "chapter");
    const root = parseManual(game);
    assert.equal(game.title, "中炮");
    assert.equal(game.chapter, "chapter");
    assert.equal(game.sourceFile, "chapter/1.XQF");
    assert.equal(game.result, "1-0");
    assert.equal(root.fen, START_FEN);
    assert.equal(root.comment, "中炮");
    assert.deepEqual(root.children.map(node => node.movement), ["h2e2", "b2e2"]);
    assert.equal(root.children[0].comment, "{main}\r\nfirst");
    assert.deepEqual(root.children[0].children.map(node => node.movement), ["h9g7", "b9c7"]);
    assert.equal(root.children[0].children[1].comment, "中炮");
    assert.equal(root.children[1].comment, "alternative");
  });
}

test("XQF recognizes black-to-move positions and missing pieces", () => {
  const positions = [...standard];
  positions[0] = 255;
  const game = parseXqf(fixture(18, [{ child: true }, { move: "h9g7" }], positions), "black.xqf");
  assert.equal(game.fen.split(" ")[1], "b");
  assert.equal(piecesFromFen(game.fen).length, 31);
  assert.equal(parseManual(game).children[0].notation, "马8进7");
});

test("invalid XQF signatures, unsupported versions, truncated and trailing records are rejected", () => {
  const bytes = fixture(18, branching);
  assert.throws(() => parseXqf(Buffer.alloc(10), "bad.xqf"), /无效/);
  const unsupported = Buffer.from(bytes);
  unsupported[2] = 19;
  assert.throws(() => parseXqf(unsupported, "bad.xqf"), /版本/);
  assert.throws(() => parseXqf(bytes.subarray(0, bytes.length - 1), "bad.xqf"), /评注|不完整/);
  assert.throws(() => parseXqf(Buffer.concat([bytes, Buffer.from([0])]), "bad.xqf"), /长度/);
});

function file(path, data) {
  return { name: path.split("/").pop(), webkitRelativePath: path.includes("/") ? path : "", arrayBuffer: async () => Uint8Array.from(data).buffer };
}

test("batch imports natural chapter order, skips unrelated files, reports damaged files and preserves successful games", async () => {
  const bytes = fixture(12, branching);
  const progress = [];
  const imported = await readXqfFiles([
    file("书/第2章/10.XQF", bytes), file("书/第1章/2.xqf", bytes), file("书/第1章/10.xqf", bytes),
    file("书/第2章/坏.xqf", Buffer.alloc(5)), file("书/说明.txt", bytes),
  ], n => progress.push(n));
  assert.deepEqual(imported.games.map(game => game.sourceFile), ["第1章/2.xqf", "第1章/10.xqf", "第2章/10.XQF"]);
  assert.deepEqual(imported.games.map(game => game.chapter), ["第1章", "第1章", "第2章"]);
  assert.equal(imported.failures.length, 1);
  assert.equal(imported.failures[0].file, "第2章/坏.xqf");
  assert.deepEqual(progress, [1, 2, 3, 4]);
  const first = mergeManualBook("书", undefined, imported.games);
  assert.equal(first.added, 3);
  const repeated = mergeManualBook("书", first.book, imported.games);
  assert.equal(repeated.added, 0);
  assert.equal(repeated.duplicates, 3);
  const additional = await readXqfFiles([file("11.xqf", bytes)]);
  const merged = mergeManualBook("书", repeated.book, additional.games);
  assert.equal(merged.book.games.length, 4);
  assert.equal(merged.added, 1);
  assert.equal(merged.book.games.find(game => game.sourceFile === "11.xqf").chapter, "未分章");
  const newChapter = await readXqfFiles([file("书/第1章/1.xqf", bytes)]);
  const sorted = mergeManualBook("书", first.book, newChapter.games);
  assert.deepEqual(sorted.book.games.map(game => game.sourceFile), ["第1章/1.xqf", "第1章/2.xqf", "第1章/10.xqf", "第2章/10.XQF"]);
});
