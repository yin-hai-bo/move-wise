<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from "vue";
import { displayPoint, moveAtPoint, piecesFromFen, squareAtPoint } from "../chess/board";
import type { Side } from "../types/game";
import { playLiftSound } from "../audio/feedback";

const props = defineProps<{ side: Side; moveSide?: Side; fen: string; selected: string | null; legalMoves: string[]; interactive: boolean; lastMove?: string; annotationMove?: string; markedSquares?: string[] }>();
const emit = defineEmits<{ squareClick: [square: string]; pieceDrop: [movement: string | null] }>();
const id = useId();
const board = ref<SVGSVGElement>();
const drag = ref<{ pointerId: number; square: string; startX: number; startY: number; offsetX: number; offsetY: number; x: number; y: number; moving: boolean } | null>(null);
let suppressClick = false;
const pickedSquare = computed(() => drag.value?.square ?? props.selected);
const pieces = computed(() => piecesFromFen(props.fen));
const displayedPieces = computed(() => pieces.value.map((piece) => ({ ...piece, ...displayPoint(piece.square, props.side) }))
  .sort((a, b) => Number(a.square === pickedSquare.value) - Number(b.square === pickedSquare.value)));
const targets = computed(() => pickedSquare.value ? props.legalMoves.filter(move => move.startsWith(pickedSquare.value!)).map(move => move.slice(2)) : []);
const dropTarget = computed(() => {
  const current = drag.value;
  if (!current?.moving) return null;
  const move = moveAtPoint(current.square, current.x, current.y, props.side, props.legalMoves);
  return move ? displayPoint(move.slice(2), props.side) : null;
});
const lastSquares = computed(() => props.lastMove ? [props.lastMove.slice(0, 2), props.lastMove.slice(2)] : []);
const squares = Array.from({ length: 90 }, (_, index) => `${String.fromCharCode(97 + index % 9)}${Math.floor(index / 9)}`);
const annotation = computed(() => {
  if (!props.annotationMove) return null;
  const from = displayPoint(props.annotationMove.slice(0, 2), props.side);
  const to = displayPoint(props.annotationMove.slice(2), props.side);
  const distance = Math.hypot(to.x - from.x, to.y - from.y);
  if (!distance) return null;
  const dx = (to.x - from.x) / distance;
  const dy = (to.y - from.y) / distance;
  return { x1: from.x + dx * 24, y1: from.y + dy * 24, x2: to.x, y2: to.y };
});

function canFocus(square: string) {
  return props.interactive && (targets.value.includes(square) || pieces.value.some(piece => piece.square === square && piece.side === (props.moveSide ?? props.side)));
}

function squareLabel(square: string) {
  const piece = pieces.value.find(piece => piece.square === square);
  return piece ? `${piece.side === "red" ? "红" : "黑"}${piece.text} ${square}` : `落点 ${square}`;
}

function boardPoint(event: MouseEvent) {
  const transform = board.value?.getScreenCTM();
  return transform ? new DOMPoint(event.clientX, event.clientY).matrixTransform(transform.inverse()) : null;
}

async function clickBoard(event: MouseEvent) {
  if (suppressClick) { suppressClick = false; return; }
  if (!props.interactive) await nextTick();
  if (!props.interactive) return;
  const point = boardPoint(event);
  if (!point) return;
  const square = squareAtPoint(point.x, point.y, props.side);
  if (square) emit("squareClick", square);
}

async function pointerDown(event: PointerEvent) {
  if (event.button !== 0 || !event.isPrimary) return;
  suppressClick = false;
  // The main window may have just ended a variation preview in the capture phase.
  if (!props.interactive) await nextTick();
  if (!props.interactive) return;
  const point = boardPoint(event);
  if (!point) return;
  const square = squareAtPoint(point.x, point.y, props.side);
  if (!square || !pieces.value.some(piece => piece.square === square && piece.side === (props.moveSide ?? props.side))) return;
  if (!props.legalMoves.some(move => move.startsWith(square))) {
    suppressClick = true;
    emit("squareClick", square);
    return;
  }
  const center = displayPoint(square, props.side);
  if (square !== pickedSquare.value) playLiftSound();
  drag.value = { pointerId: event.pointerId, square, startX: event.clientX, startY: event.clientY, offsetX: point.x - center.x, offsetY: point.y - center.y, x: center.x, y: center.y, moving: false };
  board.value?.setPointerCapture(event.pointerId);
}

async function activateSquare(square: string) {
  if (!props.interactive) await nextTick();
  if (!canFocus(square)) return;
  if (square !== pickedSquare.value && props.legalMoves.some(move => move.startsWith(square))) playLiftSound();
  emit("squareClick", square);
}

function pointerMove(event: PointerEvent) {
  const current = drag.value;
  if (!current || current.pointerId !== event.pointerId) return;
  if (!current.moving && Math.hypot(event.clientX - current.startX, event.clientY - current.startY) < 6) return;
  const point = boardPoint(event);
  if (!point) return;
  current.moving = true;
  current.x = point.x - current.offsetX;
  current.y = point.y - current.offsetY;
}

function clearDrag() {
  const current = drag.value;
  drag.value = null;
  if (current && board.value?.hasPointerCapture(current.pointerId)) board.value.releasePointerCapture(current.pointerId);
}

function pointerUp(event: PointerEvent) {
  if (drag.value?.pointerId !== event.pointerId) return;
  pointerMove(event);
  const current = drag.value!;
  if (current.moving) {
    suppressClick = true;
    const move = props.interactive ? moveAtPoint(current.square, current.x, current.y, props.side, props.legalMoves) : null;
    clearDrag();
    if (props.interactive) emit("pieceDrop", move);
  } else {
    suppressClick = true;
    if (props.interactive) emit("squareClick", current.square);
    clearDrag();
  }
}

function cancelDrag() {
  if (drag.value) suppressClick = true;
  clearDrag();
}

function pieceTransform(piece: { square: string; x: number; y: number }) {
  const current = drag.value;
  const point = current?.moving && current.square === piece.square ? current : piece;
  return `translate(${point.x}, ${point.y})`;
}

async function animateMove(movement: string) {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  await nextTick();
  const piece = board.value?.querySelector(".chess-piece.lifted");
  if (!piece) return;
  const frames = [movement.slice(0, 2), movement.slice(2)].map(square => {
    const { x, y } = displayPoint(square, props.side);
    return { transform: `translate(${x}px, ${y}px)` };
  });
  const animation = piece.animate(frames, { duration: 200, easing: "ease-in-out" });
  await animation.finished.catch(() => {});
}
defineExpose({ animateMove });

watch(() => [props.fen, props.side, props.moveSide, props.interactive], cancelDrag);
onBeforeUnmount(clearDrag);
const redFiles = ["九", "八", "七", "六", "五", "四", "三", "二", "一"];
const blackFiles = ["１", "２", "３", "４", "５", "６", "７", "８", "９"];
const marks = [{ x: 1, y: 2 }, { x: 7, y: 2 }, { x: 1, y: 7 }, { x: 7, y: 7 },
  ...[0, 2, 4, 6, 8].flatMap((x) => [{ x, y: 3 }, { x, y: 6 }])];
</script>

<template>
  <svg ref="board" class="playing-board" :class="{ interactive, dragging: drag?.moving }" viewBox="0 0 540 600" role="group" :aria-label="`象棋棋盘，${side === 'red' ? '红' : '黑'}方在下`" @click="clickBoard" @pointerdown="pointerDown" @pointermove="pointerMove" @pointerup="pointerUp" @pointercancel="cancelDrag" @lostpointercapture="cancelDrag">
    <defs>
      <linearGradient :id="id + 'board-wood'" x2="1" y2="1"><stop stop-color="#e9d4a8" /><stop offset="1" stop-color="#c8ab78" /></linearGradient>
      <radialGradient :id="id + 'game-piece'"><stop stop-color="#fff1d4" /><stop offset="1" stop-color="#dcc297" /></radialGradient>
      <marker :id="id + 'coach-arrow-head'" viewBox="0 0 10 10" refX="10" refY="5" markerWidth="5" markerHeight="5" orient="auto"><path d="M0 0L10 5L0 10Z" fill="#467b76" /></marker>
    </defs>
    <rect x="2" y="2" width="536" height="596" rx="12" fill="#5f5139" />
    <rect x="8" y="8" width="524" height="584" rx="8" :fill="`url(#${id}board-wood)`" />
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
    <g class="river-text" text-anchor="middle" dominant-baseline="central">
      <text transform="translate(130 305.5) rotate(-90)">楚</text>
      <text transform="translate(186 305.5) rotate(-90)">河</text>
      <text transform="translate(354 305.5) rotate(90)">界</text>
      <text transform="translate(410 305.5) rotate(90)">漢</text>
    </g>
    <g class="file-labels" text-anchor="middle">
      <text v-for="(file, i) in (side === 'red' ? blackFiles : redFiles)" :key="`top-${i}`" :x="46 + i * 56" y="32">{{ file }}</text>
      <text v-for="(file, i) in (side === 'red' ? redFiles : blackFiles)" :key="`bottom-${i}`" :x="46 + i * 56" y="583">{{ file }}</text>
    </g>
    <circle v-for="(square, index) in lastSquares" :key="`last-${square}`"
      :cx="displayPoint(square, side).x" :cy="displayPoint(square, side).y" :r="index === 0 ? 22 : 26"
      class="last-move" :class="{ origin: index === 0 }" />
    <circle v-if="dropTarget" :cx="dropTarget.x" :cy="dropTarget.y" r="26" class="drop-target" />
    <circle v-for="square in markedSquares ?? []" :key="`mark-${square}`" :cx="displayPoint(square, side).x" :cy="displayPoint(square, side).y" r="27" class="coach-mark" />
    <g v-for="piece in displayedPieces" :key="piece.square" class="chess-piece" :class="[piece.side, { lifted: piece.square === pickedSquare }]" :data-side="piece.side" :data-row="piece.row" :data-column="piece.column" :transform="pieceTransform(piece)">
      <ellipse v-if="piece.square === pickedSquare" cy="6" rx="22" ry="7" class="lift-shadow" />
      <g class="piece-body">
        <circle r="24" :fill="`url(#${id}game-piece)`" stroke="#a18456" />
        <circle r="20" class="piece-outline" />
        <text text-anchor="middle" dominant-baseline="central">{{ piece.text }}</text>
      </g>
    </g>
    <circle v-for="square in targets" :key="`target-${square}`" :cx="displayPoint(square, side).x" :cy="displayPoint(square, side).y" :r="pieces.some(piece => piece.square === square) ? 26 : 6" class="legal-target" :class="{ capture: pieces.some(piece => piece.square === square) }" />
    <circle v-for="square in squares" :key="square" class="square-hit" :class="{ actionable: canFocus(square) }" :cx="displayPoint(square, side).x" :cy="displayPoint(square, side).y" r="26" :data-square="square" :role="canFocus(square) ? 'button' : undefined" :tabindex="canFocus(square) ? 0 : undefined" :aria-label="canFocus(square) ? squareLabel(square) : undefined" @keydown.enter.prevent="activateSquare(square)" @keydown.space.prevent="activateSquare(square)" />
    <line v-if="annotation" v-bind="annotation" class="coach-arrow" :marker-end="`url(#${id}coach-arrow-head)`" />
    <slot />
  </svg>
</template>

<style scoped>
.playing-board { display: block; width: 100%; height: auto; overflow: visible; user-select: none; touch-action: none; }
.chess-piece { pointer-events: none; }
.outer-line { fill: none; stroke: #725c3d; stroke-width: 2; }
.grid-lines { fill: none; stroke: #826b46; stroke-width: 1; }
.river-text { fill: #78613f; font: 25px "KaiTi", "STKaiti", serif; }
.file-labels { fill: #725b3b; font: 13px "Microsoft YaHei", sans-serif; }
.piece-outline { fill: none; stroke: currentColor; stroke-width: .9; }
.chess-piece text { fill: currentColor; font: 32px var(--piece-font); }
.red { color: #a13c2e; }
.black { color: #293a32; }
.last-move { fill: none; stroke: #365d46; stroke-width: 2.5; pointer-events: none; }
.last-move.origin { stroke-width: 2; stroke-dasharray: 6 5.52; stroke-linecap: round; opacity: .8; }
.piece-body { transform: translateY(0) scale(1); filter: drop-shadow(0 3px 2px #382b1b59); transition: transform 150ms ease-out, filter 150ms ease-out; }
.lifted .piece-body { transform: translateY(-7px) scale(1.07); filter: drop-shadow(0 9px 4px #382b1b66); }
.lift-shadow { fill: #382b1b40; filter: blur(3px); pointer-events: none; }
.legal-target { fill: #395e41bb; pointer-events: none; }
.legal-target.capture { fill: none; stroke: #a43e2e; stroke-width: 3; }
.drop-target { fill: #506b4644; stroke: #58734c; stroke-width: 2; pointer-events: none; }
.coach-mark { fill: #467b7644; stroke: #467b76bb; stroke-width: 2; pointer-events: none; }
.coach-arrow { stroke: #467b76; stroke-width: 5; stroke-linecap: butt; pointer-events: none; }
.square-hit { fill: transparent; outline: none; }
.square-hit.actionable { cursor: pointer; }
.dragging, .dragging .square-hit { cursor: grabbing; }
.square-hit:focus-visible { outline: none; stroke: #fff0a6; stroke-width: 3; }
@media (prefers-reduced-motion: reduce) { .piece-body { transition: none; } }
</style>
