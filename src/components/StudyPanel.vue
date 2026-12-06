<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { chineseMove } from "../chess/notation";
import { describeMove, lastMoveContext, responseGuidance, scoreChange, scoreView } from "../chess/commentary";
import type { BoardPreview, GameOptions, GameSnapshot, PositionAnalysis } from "../types/game";

const props = defineProps<{ options: GameOptions; snapshot: GameSnapshot | null; positions: GameSnapshot[]; analyses: PositionAnalysis[]; analysisBusy: boolean; analysisError: string; busy: boolean; error: string; status: string }>();
const emit = defineEmits<{ preview: [position: BoardPreview | null]; analyze: [revision: number]; retry: [] }>();
const revealed = ref(false);
const annotation = ref<"intent" | "response" | null>(null);
const step = ref<number | null>(null);
const historyPly = ref<number | null>(null);
const revision = computed(() => historyPly.value ?? props.snapshot?.revision ?? 0);
const position = computed(() => props.positions.find(position => position.revision === revision.value) ?? props.snapshot);
const analysis = computed(() => props.analyses.find(analysis => analysis.game_id === props.snapshot?.game_id && analysis.revision === revision.value));
const evaluation = computed(() => scoreView(analysis.value));
const guidance = computed(() => responseGuidance(analysis.value));
const context = computed(() => position.value ? lastMoveContext(position.value, props.positions.find(before => before.revision === revision.value - 1)) : null);
const moves = computed(() => props.snapshot?.moves ?? []);
const line = computed(() => analysis.value?.line ?? []);
const playerTurn = computed(() => position.value?.turn === props.options.side);
const previousAnalysis = computed(() => props.analyses.find(before => before.revision === revision.value - 1));
const delta = computed(() => scoreChange(previousAnalysis.value, analysis.value));
const continuation = computed(() => {
  if (!playerTurn.value || line.value.length < 2) return null;
  const reply = line.value[1];
  return `在引擎的参考应对下，对手可能继续${chineseMove(line.value[0].fen, reply.movement)}。这取决于你的应对，并非必然着法。`;
});
const ownFeedback = computed(() => {
  if (!position.value) return null;
  for (let ply = revision.value - 1; ply > 0; ply--) {
    if (((ply - 1) % 2 === 0 ? "red" : "black") !== props.options.side) continue;
    const after = props.analyses.find(item => item.revision === ply);
    const before = props.analyses.find(item => item.revision === ply - 1);
    const change = scoreChange(before, after);
    if (!change || !before || !after) return null;
    return { label: chineseMove(before.fen, after.moves[ply - 1]), change };
  }
  return null;
});
const preview = computed<BoardPreview | null>(() => {
  const base = position.value;
  if (!base) return null;
  const frame = step.value === null || step.value === 0 ? null : line.value[step.value - 1];
  if (step.value !== null) return { fen: frame?.fen ?? base.fen, side: props.options.side, lastMove: frame?.movement ?? base.moves[base.revision - 1], label: `变化预演 · ${step.value} / ${line.value.length} 步` };
  if (historyPly.value !== null) return { fen: base.fen, side: props.options.side, lastMove: base.moves[base.revision - 1], label: `棋谱回看 · 第 ${base.revision} 步`, arrow: annotation.value === "response" ? line.value[0]?.movement : annotation.value === "intent" ? context.value?.movement : undefined };
  if (!annotation.value) return null;
  return { fen: base.fen, side: props.options.side, lastMove: base.moves[base.revision - 1], arrow: annotation.value === "intent" ? context.value?.movement : line.value[0]?.movement, marks: annotation.value === "intent" ? context.value?.marks : [], label: "棋盘标注", readOnly: false };
});
watch(preview, value => emit("preview", value), { immediate: true });
watch(() => props.snapshot?.revision, () => { reset(); });
watch(() => [props.snapshot?.game_id, revision.value, props.busy], () => {
  if (props.snapshot && (!props.busy || historyPly.value !== null)) emit("analyze", revision.value);
}, { immediate: true });
const statusText = computed(() => preview.value ? `${preview.value.fen.split(" ")[1] === "w" ? "红方" : "黑方"}行棋` : props.status);

function reset() { revealed.value = false; annotation.value = null; step.value = null; historyPly.value = null; }
function showRecommendation() { revealed.value = true; annotation.value = "response"; }
function showIntent() { annotation.value = annotation.value === "intent" ? null : "intent"; }
function startLine() { annotation.value = null; step.value = 0; }
function advanceLine(delta: number) { if (step.value !== null) step.value = Math.max(0, Math.min(line.value.length, step.value + delta)); }
function returnToPosition() { step.value = null; historyPly.value = null; annotation.value = null; }
function review(ply: number) { revealed.value = false; step.value = null; annotation.value = null; historyPly.value = ply; }
function moveLabel(index: number) {
  const before = props.positions.find(position => position.revision === index);
  return before ? chineseMove(before.fen, moves.value[index]) : "着法待载入";
}
function lineLabel(index: number) { return position.value ? chineseMove(index === 0 ? position.value.fen : line.value[index - 1].fen, line.value[index].movement) : ""; }
function lineNote(index: number) { return position.value ? describeMove(index === 0 ? position.value.fen : line.value[index - 1].fen, line.value[index].movement, line.value[index]).text : ""; }
</script>

<template>
  <div class="study-content">
    <div class="game-meta"><span class="turn-dot" /><span>{{ statusText }}</span><span class="game-setting">你执{{ options.side === 'red' ? '红' : '黑' }} · {{ options.difficulty }}</span></div>
    <div v-if="error" class="error-message" role="alert">{{ error }}<button v-if="!busy && (!snapshot || snapshot.result === 'ongoing' && snapshot.turn !== options.side)" @click="emit('retry')">重试</button></div>
    <section class="evaluation" aria-label="局势评分" :aria-busy="analysisBusy">
      <div class="evaluation-heading"><div><span class="eyebrow">局势评分</span><h2>{{ analysisBusy && !analysis ? '正在分析…' : evaluation.label }}</h2></div><span class="score">{{ evaluation.text }}</span></div>
      <div class="score-track" :class="{ empty: !analysis }" aria-hidden="true"><span :style="{ width: `${evaluation.percent}%` }" /></div>
      <div class="score-caption"><span>对手占优</span><span>{{ step !== null ? '预演中 · 评分对应起始局面' : '己方视角 · 非胜率' }}</span><span>你方占优</span></div>
      <p v-if="ownFeedback" class="own-feedback">你的上一步 · {{ ownFeedback.label }}<br />{{ ownFeedback.change }}</p>
      <p v-if="analysisError" class="analysis-error" role="alert">{{ analysisError }}<button @click="emit('analyze', revision)">重新分析</button></p>
    </section>

    <section class="explanation">
      <span class="eyebrow">{{ historyPly !== null ? '历史着法解读' : !context ? '开局思路' : playerTurn ? '对手这一步' : '你的这一步' }}</span>
      <div class="move-heading"><h2>{{ context?.label ?? '静候第一步' }}</h2><span v-if="context">{{ context.tag }}</span></div>
      <p>{{ context?.text ?? '先观察棋盘，自行思考如何展开。需要时可以查看引擎给出的参考着法。' }}</p>
      <p v-if="delta" class="muted">{{ delta }}（短时搜索估计）。</p>
      <p v-if="continuation && position?.result === 'ongoing'" class="muted">{{ continuation }}</p>
      <button v-if="context" class="text-action" :class="{ active: annotation === 'intent' }" :disabled="step !== null" :aria-pressed="annotation === 'intent'" @click="showIntent">{{ annotation === 'intent' ? '收起棋盘标注' : '在棋盘上查看作用' }} <span aria-hidden="true">↗</span></button>
    </section>
    <section v-if="position?.result === 'ongoing'" class="response-section">
      <span class="eyebrow">{{ playerTurn ? '如何应对' : '对手可能的应对' }}</span>
      <p class="response-hint">{{ analysis ? playerTurn ? guidance.hint : '目前轮到对手行棋。可查看引擎给出的参考应手，检验这一步的后续影响。' : analysisBusy ? '正在寻找参考着法与后续变化，不影响你继续思考和行棋。' : '等待引擎分析当前局面。' }}</p>
      <button v-if="!revealed && line.length" class="reveal-button" @click="showRecommendation">{{ playerTurn ? '显示推荐着法' : '查看对手参考应手' }}<span aria-hidden="true">＋</span></button>
      <div v-if="revealed && line.length" class="recommendation">
        <div class="recommendation-heading"><button class="recommended-move" :disabled="step !== null" @click="annotation = annotation === 'response' ? null : 'response'">{{ lineLabel(0) }} <span aria-hidden="true">↗</span></button><span>皮卡鱼推荐</span></div>
        <p>{{ guidance.recommendation }}</p><p class="muted">{{ guidance.forecast }}</p>
        <button v-if="step === null" class="text-action" @click="startLine">预演后续 {{ line.length }} 步 <span aria-hidden="true">→</span></button>
      </div>
      <div v-if="step !== null" class="line-preview">
        <div class="line-heading"><span>参考变化预演</span><button @click="returnToPosition">返回原局面</button></div>
        <p>{{ step === 0 ? '这是一条参考变化，双方仍可能选择其他着法。' : lineNote(step - 1) }}</p>
        <div class="line-controls"><button aria-label="预演上一步" :disabled="step === 0" @click="advanceLine(-1)">←</button><span>{{ step === 0 ? '起始局面' : lineLabel(step - 1) }} <small>{{ step }} / {{ line.length }}</small></span><button aria-label="预演下一步" :disabled="step === line.length" @click="advanceLine(1)">→</button></div>
      </div>
    </section>
    <p v-else-if="position" class="terminal-note">本局已结束。{{ position.reason === 'checkmate' ? '将死。' : position.reason === 'stalemate' ? '困毙。' : position.reason === 'rule' ? '依据完整棋谱作出规则裁决。' : '' }}</p>
    <button v-if="historyPly !== null" class="text-action" @click="returnToPosition">回到当前局面 →</button>
    <details v-if="analysis" class="analysis-method"><summary>分析依据 · 深度 {{ analysis.depth }}</summary><p>皮卡鱼实际搜索 {{ analysis.nodes.toLocaleString() }} 个节点。普通评分以 100 cp 为 1 分，M 表示 UCI 杀棋距离。评分受搜索预算影响，不等同于胜率。<br />讲解由本地模板组织；吃子与将军根据实际局面说明，后续意图仅为参考变化中的推测。</p></details>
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
.analysis-method { padding: 0 0 14px; color: #83967d; font-size: 10px; }
.analysis-method summary { cursor: pointer; }
.analysis-method p { font-size: 10px; color: #90a087; }
.own-feedback { color: #a5b595; font-size: 10px; margin-top: 12px; }
.analysis-error { color: #e8aa92; font-size: 10px; }
.analysis-error button { margin-left: 6px; color: #dfc99d; text-decoration: underline; }
.terminal-note { color: #cbb583; }
</style>
