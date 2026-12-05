<script setup lang="ts">
import { computed } from "vue";
import type { Side } from "../types/game";

const props = defineProps<{ side: Side }>();
const backRanks = {
  black: ["車", "馬", "象", "士", "將", "士", "象", "馬", "車"],
  red: ["俥", "傌", "相", "仕", "帥", "仕", "相", "傌", "俥"],
};
// 仅用于初始棋盘展示，坐标以黑方在上、红方在下为准。
const pieces = (["black", "red"] as const).flatMap((side) => [
  ...backRanks[side].map((text, x) => ({ x, y: side === "red" ? 9 : 0, text, side })),
  ...[1, 7].map((x) => ({ x, y: side === "red" ? 7 : 2, text: side === "red" ? "炮" : "砲", side })),
  ...[0, 2, 4, 6, 8].map((x) => ({ x, y: side === "red" ? 6 : 3, text: side === "red" ? "兵" : "卒", side })),
]);
const displayedPieces = computed(() => pieces.map((piece) => ({
  ...piece,
  column: props.side === "red" ? piece.x : 8 - piece.x,
  row: props.side === "red" ? piece.y : 9 - piece.y,
})));
const redFiles = ["九", "八", "七", "六", "五", "四", "三", "二", "一"];
const blackFiles = ["１", "２", "３", "４", "５", "６", "７", "８", "９"];
const marks = [{ x: 1, y: 2 }, { x: 7, y: 2 }, { x: 1, y: 7 }, { x: 7, y: 7 },
  ...[0, 2, 4, 6, 8].flatMap((x) => [{ x, y: 3 }, { x, y: 6 }])];
</script>

<template>
  <svg class="playing-board" viewBox="0 0 540 600" role="img" :aria-label="`象棋标准开局，${side === 'red' ? '红' : '黑'}方在下，红方先行`">
    <defs>
      <linearGradient id="board-wood" x2="1" y2="1"><stop stop-color="#e9d4a8" /><stop offset="1" stop-color="#c8ab78" /></linearGradient>
      <radialGradient id="game-piece"><stop stop-color="#fff1d4" /><stop offset="1" stop-color="#dcc297" /></radialGradient>
      <filter id="game-piece-shadow" x="-30%" y="-30%" width="160%" height="180%"><feDropShadow dx="0" dy="3" stdDeviation="2" flood-color="#382b1b" flood-opacity=".35" /></filter>
    </defs>
    <rect x="2" y="2" width="536" height="596" rx="12" fill="#5f5139" />
    <rect x="8" y="8" width="524" height="584" rx="8" fill="url(#board-wood)" />
    <rect x="38" y="50" width="464" height="512" class="outer-line" />
    <g class="grid-lines">
      <path v-for="row in 10" :key="`row-${row}`" :d="`M46 ${58 + (row - 1) * 55} H494`" />
      <path v-for="col in 9" :key="`col-${col}`" :d="`M${46 + (col - 1) * 56} 58 V278 M${46 + (col - 1) * 56} 333 V553`" />
      <path d="M46 278V333 M494 278V333 M214 58L326 168 M326 58L214 168 M214 443L326 553 M326 443L214 553" />
      <g v-for="mark in marks" :key="`${mark.x}-${mark.y}`" :transform="`translate(${46 + mark.x * 56}, ${58 + mark.y * 55})`">
        <path v-if="mark.x > 0" d="M-5-13V-5H-13 M-5 13V5H-13" />
        <path v-if="mark.x < 8" d="M5-13V-5H13 M5 13V5H13" />
      </g>
    </g>
    <g class="river-text" text-anchor="middle"><text x="158" y="316">楚 河</text><text x="382" y="316">漢 界</text></g>
    <g class="file-labels" text-anchor="middle">
      <text v-for="(file, i) in (side === 'red' ? blackFiles : redFiles)" :key="`top-${i}`" :x="46 + i * 56" y="32">{{ file }}</text>
      <text v-for="(file, i) in (side === 'red' ? redFiles : blackFiles)" :key="`bottom-${i}`" :x="46 + i * 56" y="583">{{ file }}</text>
    </g>
    <g v-for="piece in displayedPieces" :key="`${piece.side}-${piece.x}-${piece.y}`" class="chess-piece" :class="piece.side" :data-side="piece.side" :data-row="piece.row" :data-column="piece.column" :transform="`translate(${46 + piece.column * 56}, ${58 + piece.row * 55})`">
      <circle r="24" fill="url(#game-piece)" filter="url(#game-piece-shadow)" stroke="#a18456" />
      <circle r="20" class="piece-outline" />
      <text text-anchor="middle" dominant-baseline="central">{{ piece.text }}</text>
    </g>
  </svg>
</template>

<style scoped>
.playing-board { display: block; width: 100%; height: auto; user-select: none; }
.outer-line { fill: none; stroke: #725c3d; stroke-width: 2; }
.grid-lines { fill: none; stroke: #826b46; stroke-width: 1; }
.river-text { fill: #78613f; font: 25px "KaiTi", "STKaiti", serif; letter-spacing: 8px; }
.file-labels { fill: #725b3b; font: 13px "Microsoft YaHei", sans-serif; }
.piece-outline { fill: none; stroke: currentColor; stroke-width: .9; }
.chess-piece text { fill: currentColor; font: 32px "KaiTi", "STKaiti", "SimSun", serif; }
.red { color: #a13c2e; }
.black { color: #293a32; }
</style>
