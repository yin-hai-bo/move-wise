<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { coachExample, type BoardPreview } from "../chess/coachPrototype";
import { chineseMove } from "../chess/notation";
import type { GameOptions, GameSnapshot } from "../types/game";

// 单版交互原型：实战区不提供模拟分析；示例可独立退出，不写入真实棋局。
const props = defineProps<{ options: GameOptions; snapshot: GameSnapshot | null; positions: GameSnapshot[]; busy: boolean; error: string; status: string; prototype?: boolean }>();
const emit = defineEmits<{ preview: [position: BoardPreview | null]; retry: [] }>();
const sample = ref(!!props.prototype);
const revealed = ref(false);
const annotation = ref<"intent" | "response" | null>(null);
const step = ref<number | null>(null);
const historyPly = ref<number | null>(null);
const moves = computed(() => sample.value ? coachExample.moves : props.snapshot?.moves ?? []);
const moveLabels = computed(() => sample.value ? coachExample.labels : moves.value.map((move, index) => {
  const before = props.positions.find(position => position.revision === index);
  if (!before) return "着法待载入";
  return chineseMove(before.fen, move);
}));
const viewingHistory = computed(() => historyPly.value !== null);
const opponentMove = computed(() => {
  if (sample.value) return "马8进7";
  const opponentMoves = moveLabels.value.filter((_, index) => (index % 2 === 0 ? "red" : "black") !== props.options.side);
  return opponentMoves[opponentMoves.length - 1] ?? null;
});
const preview = computed<BoardPreview | null>(() => {
  if (sample.value) {
    const ply = historyPly.value;
    const current = step.value === null || step.value === 0 ? null : coachExample.line[step.value - 1];
    return {
      fen: ply !== null ? coachExample.history[ply] : current?.fen ?? coachExample.history[2],
      side: "red",
      lastMove: ply !== null ? coachExample.moves[ply - 1] : current?.move ?? "h9g7",
      arrow: ply !== null || step.value !== null ? undefined : annotation.value === "intent" ? "g7e6" : annotation.value === "response" ? "b0c2" : undefined,
      marks: ply === null && step.value === null && annotation.value === "intent" ? ["e6", "g7"] : [],
      label: ply !== null ? `示例棋谱 · 第 ${ply} 步` : step.value !== null ? `示例变化预演 · ${step.value} / 3 步` : "示例棋局 · 红方视角",
    };
  }
  const position = props.positions.find(position => position.revision === historyPly.value);
  return position ? { fen: position.fen, side: props.options.side, lastMove: position.moves[position.moves.length - 1], label: `棋谱回看 · 第 ${position.revision} 步` } : null;
});
watch(preview, position => emit("preview", position), { immediate: true });
const statusText = computed(() => preview.value ? `${preview.value.fen.split(" ")[1] === "w" ? "红方" : "黑方"}行棋` : props.status);
watch(() => props.snapshot?.revision, () => { if (!sample.value) historyPly.value = null; });

function reset() {
  revealed.value = false;
  annotation.value = null;
  step.value = null;
  historyPly.value = null;
}
function toggleSample() { reset(); sample.value = !sample.value; }
function showRecommendation() { revealed.value = true; annotation.value = "response"; }
function showIntent() { annotation.value = annotation.value === "intent" ? null : "intent"; }
function startLine() { annotation.value = null; step.value = 0; }
function advanceLine(delta: number) { if (step.value !== null) step.value = Math.max(0, Math.min(3, step.value + delta)); }
function returnToPosition() { step.value = null; historyPly.value = null; annotation.value = null; }
function review(ply: number) { step.value = null; annotation.value = null; historyPly.value = ply; }
function moveLabel(index: number) {
  return moveLabels.value[index];
}
</script>

<template>
  <div class="study-content">
    <div class="game-meta"><span class="turn-dot" /><span>{{ statusText }}</span><span class="game-setting">{{ sample ? '示例棋局' : `你执${options.side === 'red' ? '红' : '黑'} · ${options.difficulty}` }}</span></div>
    <div v-if="sample" class="sample-notice"><span>交互示例 · 非实战分析</span><button @click="toggleSample">{{ prototype ? '退出示例' : '返回实战' }}</button></div>
    <div v-if="error && !sample" class="error-message" role="alert">{{ error }}<button v-if="!busy && (!snapshot || snapshot.result === 'ongoing' && snapshot.turn !== options.side)" @click="emit('retry')">重试</button></div>

    <section class="evaluation" aria-label="局势评分">
      <div class="evaluation-heading"><div><span class="eyebrow">局势评分</span><h2>{{ viewingHistory ? '回看局面' : step !== null ? '变化预演' : sample ? '你方稍优' : '尚无评分' }}</h2></div><span class="score">{{ sample && !viewingHistory && step === null ? '+0.3' : '—' }}</span></div>
      <div class="score-track" :class="{ empty: !sample || viewingHistory || step !== null }" aria-hidden="true"><span /></div>
      <div class="score-caption"><span>对手占优</span><span>{{ step !== null ? '预演不影响实战' : sample ? '示例评分 · 己方视角' : '正分表示对你有利' }}</span><span>你方占优</span></div>
    </section>

    <template v-if="sample && !viewingHistory">
      <section class="explanation">
        <span class="eyebrow">对手这一步</span>
        <div class="move-heading"><h2>马8进7</h2><span>出动子力</span></div>
        <p>黑马跃出，保护中卒，同时腾出底线空间，便于车参与战斗。</p>
        <p class="muted">这步没有直接的吃子威胁，重点是发展子力，为后续展开做准备。</p>
        <button class="text-action" :class="{ active: annotation === 'intent' }" :disabled="step !== null" :aria-pressed="annotation === 'intent'" @click="showIntent">{{ annotation === 'intent' ? '收起棋盘标注' : '在棋盘上查看作用' }} <span aria-hidden="true">↗</span></button>
      </section>
      <section class="response-section">
        <span class="eyebrow">如何应对</span>
        <p class="response-hint">先出动马，兼顾中路防守，再准备出车。不必急于进攻。</p>
        <button v-if="!revealed" class="reveal-button" @click="showRecommendation">显示推荐着法<span aria-hidden="true">＋</span></button>
        <div v-else class="recommendation">
          <div class="recommendation-heading"><button class="recommended-move" :disabled="step !== null" @click="annotation = annotation === 'response' ? null : 'response'">马八进七 <span aria-hidden="true">↗</span></button><span>示例推荐</span></div>
          <p>稳步出子，护住中兵，让车更快参与战斗。</p>
          <button v-if="step === null" class="text-action" @click="startLine">预演后续三步 <span aria-hidden="true">→</span></button>
        </div>
        <div v-if="step !== null" class="line-preview">
          <div class="line-heading"><span>变化预演</span><button @click="returnToPosition">返回原局面</button></div>
          <p>{{ step === 0 ? '从当前局面开始，看看双方如何展开。' : coachExample.line[step - 1].note }}</p>
          <div class="line-controls"><button aria-label="预演上一步" :disabled="step === 0" @click="advanceLine(-1)">←</button><span>{{ step === 0 ? '起始局面' : coachExample.line[step - 1].label }} <small>{{ step }} / 3</small></span><button aria-label="预演下一步" :disabled="step === 3" @click="advanceLine(1)">→</button></div>
        </div>
      </section>
    </template>
    <section v-else class="analysis-empty">
      <span class="eyebrow">{{ viewingHistory ? '历史局面' : '对手这一步' }}</span>
      <h2>{{ viewingHistory ? `第 ${historyPly} 步` : opponentMove ?? '静候第一步' }}</h2>
      <p>{{ viewingHistory ? '此处将展示所选局面的评分与解说。' : busy ? snapshot ? '对手正在思考，落子后将在这里解读这一步。' : '正在准备棋局…' : '评分与解说尚未接入。先体验一下解说、标注和变化预演的交互。' }}</p>
      <button v-if="viewingHistory" class="text-action" @click="returnToPosition">回到当前局面 →</button>
      <button v-else class="reveal-button" :disabled="busy && !!snapshot" @click="toggleSample">查看交互示例<span aria-hidden="true">→</span></button>
    </section>

    <details class="move-history">
      <summary>着法记录<span>{{ moves.length }} 步</span></summary>
      <div v-if="moves.length" class="history-list"><button class="initial-position" @click="review(0)">初始局面</button><button v-for="(_, index) in moves" :key="index" :class="{ current: historyPly === index + 1 }" @click="review(index + 1)"><span>{{ Math.floor(index / 2) + 1 }}. {{ index % 2 === 0 ? '红方' : '黑方' }}</span><span>{{ moveLabel(index) }}</span></button></div>
      <p v-else class="history-empty">走棋后将在这里记录双方着法。</p>
    </details>
  </div>
</template>

<style scoped>
.study-content { min-height: 0; overflow-y: auto; padding: 2px 4px 12px 0; scrollbar-width: thin; scrollbar-color: #59694a55 transparent; }
button { border: 0; background: none; color: inherit; padding: 0; }
button:disabled { cursor: default; opacity: .4; }
.game-meta { display: flex; align-items: center; gap: 7px; color: #c9d0bf; font-size: 11px; }
.turn-dot { width: 5px; height: 5px; border-radius: 50%; background: #d5b77d; }
.game-setting { margin-left: auto; color: #919f8b; font-size: 10px; }
.sample-notice { display: flex; justify-content: space-between; gap: 8px; padding: 8px 10px; margin-top: 10px; border-radius: 3px; background: #cbb17b10; color: #c3ac82; font-size: 10px; }
.sample-notice button { text-decoration: underline; text-underline-offset: 3px; }
.evaluation { padding: 18px 0 16px; border-bottom: 1px solid #c3d1b51a; }
.evaluation-heading { display: flex; align-items: center; justify-content: space-between; }
.eyebrow { display: inline-block; margin: 0; color: #91a087; font-size: 10px; font-weight: 400; letter-spacing: 1px; }
h2 { font-size: 17px; font-weight: 500; color: #e3e6dc; margin: 9px 0 0; }
.score { color: #d9c292; font-size: 30px; line-height: 1; font-weight: 300; font-variant-numeric: tabular-nums; }
.score-track { height: 4px; border-radius: 3px; background: #435546; margin-top: 17px; overflow: hidden; }
.score-track span { display: block; float: right; width: 56%; height: 100%; background: #d8c296; }
.score-track.empty span { width: 50%; background: #72806c; }
.score-caption { display: flex; justify-content: space-between; gap: 5px; color: #82917b; font-size: 8px; margin-top: 6px; }
.explanation { padding: 16px 0 14px; border-bottom: 1px solid #c3d1b51a; }
.move-heading { display: flex; align-items: baseline; gap: 12px; }
.move-heading h2 { font: 23px "STSong", "SimSun", serif; letter-spacing: 1px; margin-top: 10px; }
.move-heading > span { color: #98a58e; font-size: 10px; }
p { font-size: 12px; color: #c1cbb6; line-height: 1.9; margin: 10px 0 0; }
p.muted { color: #90a087; font-size: 11px; margin-top: 7px; }
.text-action { display: inline-flex; align-items: center; gap: 8px; color: #cbb583; font-size: 11px; margin-top: 13px; }
.text-action:hover, .text-action.active { color: #f0d39a; }
.response-section { padding: 14px 0; }
.response-hint { margin-top: 9px; }
.reveal-button { display: flex; width: 100%; justify-content: space-between; align-items: center; padding: 11px 14px; margin-top: 16px; background: #d7bd8914; border: 1px solid #b8a17155; border-radius: 4px; color: #dfc99d; font-size: 12px; }
.reveal-button:hover { background: #d7bd8922; border-color: #b8a17199; }
.recommendation { margin-top: 14px; padding: 12px 14px; border-left: 2px solid #cbb27c; background: #cbb27c0a; }
.recommendation-heading { display: flex; align-items: center; justify-content: space-between; }
.recommended-move { font-size: 16px; color: #dfc99d; }
.recommended-move span { font-size: 12px; margin-left: 5px; }
.recommendation-heading > span { font-size: 9px; color: #8e9d83; }
.recommendation p { font-size: 11px; color: #a7b29a; margin-top: 8px; }
.line-preview { margin-top: 14px; border: 1px solid #82957533; border-radius: 4px; padding: 12px; background: #15251c; }
.line-heading { display: flex; justify-content: space-between; font-size: 10px; color: #c7b486; }
.line-heading button { color: #b0bea4; text-decoration: underline; text-underline-offset: 3px; }
.line-preview p { font-size: 11px; min-height: 40px; color: #a7b29a; margin-top: 10px; }
.line-controls { display: flex; justify-content: space-between; align-items: center; margin-top: 10px; gap: 8px; }
.line-controls button { width: 29px; height: 27px; border: 1px solid #82957544; border-radius: 3px; color: #dfc99d; }
.line-controls > span { color: #d4d9c9; font-size: 11px; }
.line-controls small { font-size: 9px; color: #91a087; margin-left: 8px; }
.analysis-empty { padding: 24px 0; }
.analysis-empty p { color: #93a18b; font-size: 11px; }
.move-history { border-top: 1px solid #c3d1b51a; margin-top: 2px; padding-top: 15px; }
.move-history summary { cursor: pointer; font-size: 11px; color: #a9b59f; }
.move-history summary > span { float: right; color: #7e8e76; font-size: 10px; }
.history-list { margin-top: 10px; max-height: 150px; overflow-y: auto; }
.history-list button { display: flex; justify-content: space-between; width: 100%; padding: 9px 6px; font-size: 11px; color: #c1b38f; border-radius: 3px; }
.history-list button > span:first-child { color: #8fa084; }
.history-list button:hover, .history-list button.current { background: #cbb27c13; }
.history-list button.initial-position { color: #8fa084; font-size: 10px; }
.history-empty { font-size: 10px; color: #8fa084; }
.error-message { padding: 10px 0; font-size: 11px; line-height: 1.8; color: #e8aa92; }
.error-message button { margin-left: 8px; color: #dfc99d; text-decoration: underline; }
</style>
