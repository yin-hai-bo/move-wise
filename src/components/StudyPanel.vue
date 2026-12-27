<script setup lang="ts">
import { undoSteps } from "../chess/playMode";
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { emitTo, listen } from "@tauri-apps/api/event";
import AiExplanation from "./AiExplanation.vue";
import GameReview from "./GameReview.vue";
import { showGameReview } from "../chess/gameReview";
import ScoreHistory from "./ScoreHistory.vue";
import { moveHistoryEvents, moveHistoryWindow } from "../moveHistory";
import { compareLines, type Branch, linePreviewEvents, linePreviewWindow, type LinePreview } from "../linePreview";
import { scoreOutcome } from "../chess/scoreHistory";
import { chineseMove } from "../chess/notation";
import { hasOpponentMoveVariation, lastMoveContext, responseGuidance, scoreChange, scoreDropExplanation, scoreText, scoreView } from "../chess/commentary";
import type { BoardPreview, EngineReplies, GameOptions, GameSnapshot, PositionAnalysis } from "../types/game";

const props = defineProps<{ matchMode: boolean; review: boolean; options: GameOptions; snapshot: GameSnapshot | null; positions: GameSnapshot[]; analyses: PositionAnalysis[]; candidates: EngineReplies | null; analysisBusy: boolean; analysisError: string; busy: boolean; error: string; status: string }>();
const emit = defineEmits<{ analyzed: [item: PositionAnalysis]; changeMode: [match: boolean]; preview: [position: BoardPreview | null]; analyze: [revision: number]; chooseReply: [movement: string]; makeMove: [movement: string]; undo: []; retry: [] }>();
const gameReview = ref<InstanceType<typeof GameReview>>();
const reviewRunning = ref(false);
const revealed = ref(false);
const annotation = ref<"response" | null>(null);
const step = ref<number | null>(null);
const historyPly = ref<number | null>(null);
const hoveredReply = ref<string | null>(null);
const replyChoices = computed(() => props.candidates?.game_id === props.snapshot?.game_id && props.candidates?.revision === props.snapshot?.revision ? props.candidates?.choices ?? [] : []);
const previewedReply = computed(() => replyChoices.value.find(choice => choice.movement === hoveredReply.value));
const playingMatch = computed(() => props.matchMode && props.snapshot?.result === "ongoing");
const showReplyChoices = computed(() => !props.matchMode && !props.review && historyPly.value === null && props.snapshot?.result === "ongoing" && props.snapshot.turn !== props.options.side);
const revision = computed(() => historyPly.value ?? props.snapshot?.revision ?? 0);
const waitingForFirstMove = computed(() => props.options.side === "red" && revision.value === 0);
const position = computed(() => props.positions.find(position => position.revision === revision.value) ?? props.snapshot);
const analysis = computed(() => props.analyses.find(analysis => analysis.game_id === props.snapshot?.game_id && analysis.revision === revision.value));
const evaluation = computed(() => scoreView(analysis.value));
const guidance = computed(() => responseGuidance(analysis.value));
const context = computed(() => position.value ? lastMoveContext(position.value, props.positions.find(before => before.revision === revision.value - 1)) : null);
const moves = computed(() => props.snapshot?.moves ?? []);
const line = computed(() => analysis.value?.line ?? []);
const mistakePly = ref<number | null>(null);
const comparePly = computed(() => mistakePly.value ?? Math.max(1, revision.value));
const comparisonPair = computed(() => {
  if (playingMatch.value || reviewRunning.value || props.analysisBusy || props.busy || !moves.value.length) return null;
  const ply = comparePly.value;
  const before = gameReview.value?.verified(ply - 1);
  const after = gameReview.value?.verified(ply);
  if (before && after) return { before, after };
  const find = (n: number) => props.analyses.find(item => item.game_id === props.snapshot?.game_id && item.revision === n);
  return { before: find(ply - 1), after: find(ply) };
});
const comparison = computed(() => {
  const pair = comparisonPair.value;
  return pair?.before && pair.after ? compareLines(pair.before, pair.after) : null;
});
const branch = ref<Branch | null>(null);
const activeComparison = computed(() => branch.value ? comparison.value : null);
const variation = computed(() => branch.value && activeComparison.value ? activeComparison.value[branch.value] : null);
const frames = computed(() => variation.value?.frames ?? line.value);
watch(step, value => { if (value === null) branch.value = null; }, { flush: "sync" });

function selectBranch(value: Branch) {
  if (!comparison.value) return;
  branch.value = value;
  startLine();
}

const playerTurn = computed(() => position.value?.turn === props.options.side);
const canAdoptRecommendation = computed(() => !props.review && !props.busy && historyPly.value === null && props.snapshot?.result === "ongoing" && props.snapshot.turn === props.options.side && analysis.value?.revision === props.snapshot.revision && props.snapshot.legal_moves.includes(line.value[0]?.movement ?? ""));
const previousAnalysis = computed(() => props.analyses.find(before => before.revision === revision.value - 1));
const aiEvidence = computed(() => {
  const focus = mistakePly.value ?? revision.value;
  const before = props.positions.find(item => item.revision === focus - 1);
  const after = props.positions.find(item => item.revision === focus);
  const find = (ply: number) => props.analyses.find(item => item.game_id === props.snapshot?.game_id && item.revision === ply);
  const pair = comparisonPair.value;
  const annotate = (item: PositionAnalysis | undefined) => item && ({
    ...item,
    line: item.line.map((frame, index) => ({
      ...frame, label: chineseMove(index ? item.line[index - 1].fen : item.fen, frame.movement),
    })),
  });
  return {
    playerSide: props.options.side, focusPly: focus,
    actualMove: before && after ? chineseMove(before.fen, after.moves[focus - 1]) : undefined,
    before, after,
    beforeAnalysis: annotate(mistakePly.value ? pair?.before ?? find(focus - 1) : find(focus - 1)),
    afterAnalysis: annotate(mistakePly.value ? pair?.after ?? find(focus) : find(focus)),
  };
});
const delta = computed(() => scoreChange(previousAnalysis.value, analysis.value));
const dropExplanation = computed(() => scoreDropExplanation(previousAnalysis.value, analysis.value));
const canPreviewOpponentVariation = computed(() => hasOpponentMoveVariation(analysis.value));
const preview = computed<BoardPreview | null>(() => {
  const base = activeComparison.value?.before ?? position.value;
  if (!base) return null;
  const frame = step.value === null || step.value === 0 ? null : frames.value[step.value - 1];
  if (step.value !== null) {
    const title = branch.value === "played" ? "实战与反击" : branch.value === "recommended" ? "推荐变化" : "变化预演";
    return {
      fen: frame?.fen ?? base.fen, side: props.options.side, lastMove: frame?.movement ?? base.moves[base.revision - 1],
      arrow: branch.value && !frame ? frames.value[0]?.movement : undefined,
      label: `${title} · ${step.value} / ${frames.value.length} 步`,
    };
  }
  if (historyPly.value !== null) return { fen: base.fen, side: props.options.side, lastMove: base.moves[base.revision - 1], label: `棋谱回看 · 第 ${base.revision} 步`, arrow: annotation.value === "response" ? line.value[0]?.movement : undefined };
  if (previewedReply.value && showReplyChoices.value) return { fen: base.fen, side: props.options.side, lastMove: base.moves[base.revision - 1], arrow: previewedReply.value.movement, label: `电脑应手预览 · ${replyLabel(previewedReply.value.movement)}`, readOnly: false };
  if (!annotation.value) return null;
  return { fen: base.fen, side: props.options.side, lastMove: base.moves[base.revision - 1], arrow: line.value[0]?.movement, label: "棋盘标注", readOnly: false };
});
watch(preview, value => emit("preview", value), { immediate: true });
watch(() => [props.snapshot?.game_id, props.snapshot?.revision, props.matchMode], () => { reset(); });
watch(() => props.candidates, () => { hoveredReply.value = null; });
watch(() => [props.snapshot?.game_id, revision.value, props.busy], () => {
  if (!reviewRunning.value && props.snapshot && (!props.busy || historyPly.value !== null)) emit("analyze", revision.value);
}, { immediate: true });
const statusText = computed(() => playingMatch.value && props.busy && props.snapshot?.turn !== props.options.side ? "电脑思考中…" : showReplyChoices.value ? previewedReply.value ? "应手预览 · 尚未落子" : props.busy ? "正在搜索电脑应手…" : "等待选择电脑应手" : preview.value ? `${preview.value.fen.split(" ")[1] === "w" ? "红方" : "黑方"}行棋` : props.status);

function reset() { mistakePly.value = null; revealed.value = false; annotation.value = null; step.value = null; historyPly.value = null; hoveredReply.value = null; }
function showRecommendation() { revealed.value = true; }
function previewRecommendation() {
  if (!props.busy && step.value === null) annotation.value = "response";
}
function startLine() { annotation.value = null; hoveredReply.value = null; step.value = 0; }
function advanceLine(delta: number) { if (step.value !== null) step.value = Math.max(0, Math.min(frames.value.length, step.value + delta)); }
function returnToPosition() { mistakePly.value = null; step.value = null; historyPly.value = null; annotation.value = null; hoveredReply.value = null; }
function cancelLinePreview() {
  if (step.value !== null) returnToPosition();
}
defineExpose({ cancelLinePreview, historyPly });

function handleOutsidePreview(event: Event) {
  if (step.value === null) return;
  if (event instanceof PointerEvent && event.type === "pointerdown" && (event.button !== 0 || !event.isPrimary)) return;
  if (event instanceof KeyboardEvent && event.key !== "Enter" && event.key !== " ") return;
  if (event.target instanceof Element && event.target.closest(".history-toggle")) return;
  cancelLinePreview();
}

const outsidePreviewEvents = ["pointerdown", "click", "keydown"];
onMounted(() => {
  for (const event of outsidePreviewEvents) window.addEventListener(event, handleOutsidePreview, true);
});
onUnmounted(() => {
  for (const event of outsidePreviewEvents) window.removeEventListener(event, handleOutsidePreview, true);
});

function review(ply: number) {
  reset();
  if (ply < moves.value.length) historyPly.value = ply;
}
function reviewMistake(plyBefore: number) {
  review(plyBefore);
  mistakePly.value = plyBefore + 1;
}
function replyLabel(movement: string) { return props.snapshot ? chineseMove(props.snapshot.fen, movement) : ""; }
function previewReply(movement: string) {
  if (props.busy || step.value !== null || !replyChoices.value.some(choice => choice.movement === movement)) return;
  annotation.value = null;
  hoveredReply.value = movement;
}
function chooseReply(movement: string) {
  if (props.busy || step.value !== null || !replyChoices.value.some(choice => choice.movement === movement)) return;
  emit("chooseReply", movement);
}
async function adoptRecommendation() {
  await nextTick();
  if (canAdoptRecommendation.value) emit("makeMove", line.value[0].movement);
}
function moveLabel(index: number) {
  const before = props.positions.find(position => position.revision === index);
  return before ? chineseMove(before.fen, moves.value[index]) : "着法待载入";
}
const desktop = isTauri();
const historyOpen = ref(false);
const historyBusy = ref(false);
const historyError = ref("");
const lineError = ref("");
const moveHistory = computed(() => ({
  gameId: props.snapshot?.game_id ?? null,
  moves: moves.value.map((_, index) => moveLabel(index)),
  selectedPly: revision.value,
  marks: gameReview.value?.marks ?? {},
}));

function publishHistory() {
  return emitTo(moveHistoryWindow, moveHistoryEvents.update, moveHistory.value);
}

async function setHistoryOpen(visible: boolean, keepPreview = false) {
  if (historyBusy.value || historyOpen.value === visible) return;
  historyBusy.value = true;
  historyError.value = "";
  try {
    if (visible) await publishHistory();
    await invoke("set_study_panel_visible", { label: moveHistoryWindow, visible });
    historyOpen.value = visible;
    if (!visible && !(keepPreview && step.value !== null)) returnToPosition();
  } catch {
    historyError.value = "着法记录窗口操作失败，请重试。";
  } finally {
    historyBusy.value = false;
  }
}

const linePanel = computed<LinePreview | null>(() => {
  if (step.value === null) return null;
  return {
    step: step.value,
    moves: variation.value?.moves ?? line.value.map((_, index) => lineLabel(index)),
    comparison: activeComparison.value && branch.value && variation.value ? {
      ply: activeComparison.value.ply, branch: branch.value,
      played: activeComparison.value.played.caption, recommended: activeComparison.value.recommended.caption,
      hints: variation.value.hints,
    } : undefined,
  };
});

function publishLine() {
  if (linePanel.value) return emitTo(linePreviewWindow, linePreviewEvents.update, linePanel.value);
}

if (desktop) {
  watch([historyOpen, moveHistory], () => {
    if (historyOpen.value) void publishHistory().catch(() => { historyError.value = "着法记录同步失败。"; });
  });
  watch(linePanel, (current, previous) => {
    if (current) {
      lineError.value = "";
      void publishLine()?.catch(() => { lineError.value = "参考变化同步失败。"; });
    }
    if (Boolean(current) !== Boolean(previous)) {
      void invoke("set_study_panel_visible", { label: linePreviewWindow, visible: Boolean(current) }).catch(() => {
        lineError.value = "参考变化窗口操作失败，请重试。";
        if (current && linePanel.value) step.value = null;
      });
    }
  });
  const listeners = [
    listen(moveHistoryEvents.ready, () => { void publishHistory().catch(() => {}); }),
    listen(moveHistoryEvents.close, () => { void setHistoryOpen(false); }),
    listen<{ gameId: number; ply: number }>(moveHistoryEvents.review, ({ payload }) => {
      if (historyOpen.value && payload.gameId === props.snapshot?.game_id
        && Number.isInteger(payload.ply) && payload.ply >= 0 && payload.ply <= moves.value.length) review(payload.ply);
    }),
    listen(linePreviewEvents.ready, () => { void publishLine()?.catch(() => {}); }),
    listen(linePreviewEvents.close, () => { step.value = null; }),
    listen<Branch | "start">(linePreviewEvents.select, ({ payload }) => {
      if (!activeComparison.value) return;
      if (payload === "start") step.value = 0;
      else if (payload === "played" || payload === "recommended") selectBranch(payload);
    }),
    listen<number>(linePreviewEvents.advance, ({ payload }) => {
      if (payload === -1 || payload === 1) advanceLine(payload);
    }),
  ];
  const registered = Promise.allSettled(listeners);
  onUnmounted(() => {
    void registered.then(results => {
      for (const result of results) {
        if (result.status === "fulfilled") result.value();
      }
    });
    for (const label of [moveHistoryWindow, linePreviewWindow]) {
      void invoke("set_study_panel_visible", { label, visible: false }).catch(() => {});
    }
  });
}
function lineLabel(index: number) { return position.value ? chineseMove(index === 0 ? position.value.fen : line.value[index - 1].fen, line.value[index].movement) : ""; }
</script>

<template>
  <div class="study-content">
    <div class="study-fixed">
      <div class="game-meta">
        <span class="turn-dot" /><span>{{ statusText }}</span>
        <span v-if="props.review" class="game-setting">棋谱复盘</span><span v-else class="game-setting">你执{{ options.side === 'red' ? '红' : '黑' }} · {{ options.difficulty }}</span>
        <button v-if="!props.review" class="undo-move" :disabled="busy || !snapshot || !undoSteps(snapshot, matchMode)" :title="matchMode ? '退回到你上次落子前' : '撤回最近一着，可连续悔棋至开局'" @click="emit('undo')">
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M6 2.5 2.5 6 6 9.5M2.5 6h7a3.5 3.5 0 0 1 0 7H7" />
          </svg>
          悔棋
        </button>
      </div>
      <div v-if="!props.review && snapshot?.result === 'ongoing'" class="mode-switch" role="group" aria-label="对弈模式">
        <button v-for="match in [false, true]" :key="String(match)" type="button" :aria-pressed="matchMode === match"
          :disabled="busy || historyPly !== null || step !== null" @click="emit('changeMode', match)">
          {{ match ? '实战模式' : '学习模式' }}
        </button>
      </div>
      <div v-if="error" class="error-message" role="alert">{{ error }}<button v-if="!props.review && !busy && (!snapshot || snapshot.result === 'ongoing' && snapshot.turn !== options.side)" @click="emit('retry')">重试</button></div>
      <GameReview ref="gameReview" :source="options.loaded?.name" v-if="snapshot && showGameReview(snapshot, props.review, matchMode)"
        :key="`${snapshot.game_id}-${snapshot.revision}`" :game="snapshot" :moves="moveHistory.moves" :analyses="analyses"
        :loaded-through="options.loaded ? options.loaded.history.length - 1 : -1"
        :busy="busy || analysisBusy" :selected="historyPly" @review="reviewMistake"
        @running="reviewRunning = $event" @analyzed="emit('analyzed', $event)" />
    </div>
    <div class="study-scroll">
      <Teleport defer to="#board-evaluation">
      <div v-if="playingMatch" class="match-actions"><slot name="score-action" /></div>
      <section v-else class="evaluation" aria-label="局势评分" :aria-busy="analysisBusy">
        <div class="evaluation-heading"><div><span class="eyebrow">局势评分</span><h2>{{ analysisBusy && !analysis ? '正在分析…' : evaluation.label }}</h2></div><span class="score">{{ scoreOutcome(analysis) ?? evaluation.text }}</span></div>
        <ScoreHistory :marks="moveHistory.marks" :moves="moveHistory.moves" :busy="busy" @review="review" :snapshot="snapshot" :analyses="analyses" :revision="revision">
          <template #action><slot name="score-action" /></template>
        </ScoreHistory>
      </section>
      </Teleport>

      <section v-if="showReplyChoices" class="reply-section" aria-label="电脑候选应手" :aria-busy="busy">
        <div class="reply-heading"><h2>选择电脑应手</h2><span v-if="replyChoices.length">{{ replyChoices.length }} 条候选</span></div>
        <p class="reply-caption">评分以己方为准，正分对你有利，负分对电脑有利。</p>
        <p v-if="!replyChoices.length" class="muted">{{ busy ? '皮卡鱼正在搜索不同应手…' : '候选尚未就绪，请重试。' }}</p>
        <div v-else class="reply-options">
          <button v-for="(choice, index) in replyChoices" :key="choice.movement" class="reply-option" :class="{ previewing: hoveredReply === choice.movement }" :disabled="busy" @mouseenter="previewReply(choice.movement)" @mouseleave="hoveredReply = null" @focus="previewReply(choice.movement)" @blur="hoveredReply = null" @click="chooseReply(choice.movement)">
            <span><strong>{{ index + 1 }}. {{ replyLabel(choice.movement) }}</strong><small>{{ index === 0 ? '引擎首选 · ' : '' }}深度 {{ choice.depth }}</small></span><span class="reply-score">{{ scoreText(choice.score) }}</span>
          </button>
          <p v-if="replyChoices.length === 1" class="reply-caption">{{ snapshot?.legal_moves.length === 1 ? '当前仅有一条合法应手。' : '本次搜索得到一条已评分候选。' }}</p>
        </div>
      </section>

      <button v-if="comparison && step === null" class="compare-button" @click="selectBranch('played')">
        对比第 {{ comparison.ply }} 步 · {{ comparison.played.moves[0] }} 与推荐走法
      </button>
      <p v-else-if="step === null && comparisonPair && (props.review || historyPly !== null)" class="muted">
        {{ comparisonPair.before?.line[0]?.movement === moves[comparePly - 1]
            ? `第 ${comparePly} 步与引擎首选相同。` : "暂无可对比的变化，可先分析整局。" }}
      </p>
      <AiExplanation v-if="!playingMatch && position && desktop"
        :identity="`${snapshot?.game_id}-${snapshot?.revision}-${revision}-${comparePly}`"
        :evidence="aiEvidence" :disabled="busy || analysisBusy || reviewRunning || step !== null || !aiEvidence.afterAnalysis" />
      <section v-if="playingMatch" class="explanation">
        <span class="eyebrow">{{ historyPly !== null ? '历史着法' : '最近着法' }}</span>
        <div v-if="context" class="move-heading"><h2>{{ context.label }}</h2></div>
        <p class="muted">电脑自动应手。切换到学习模式可查看评分和推荐着法。</p>
      </section>
      <section v-else-if="!waitingForFirstMove" class="explanation">
        <span class="eyebrow">{{ historyPly !== null ? '历史着法解读' : !context ? '开局思路' : playerTurn ? '对手这一步' : '你的这一步' }}</span>
        <div class="move-heading"><h2>{{ context?.label ?? '静候第一步' }}</h2></div>
        <p v-if="delta" class="muted">{{ delta }}（短时搜索估计）。</p>
        <p v-if="dropExplanation" class="muted">{{ dropExplanation }}</p>
        <button v-if="(dropExplanation || canPreviewOpponentVariation) && step === null" class="text-action" @click="startLine">预演参考变化 <span aria-hidden="true">→</span></button>
      </section>
      <section v-if="!playingMatch && !waitingForFirstMove && !showReplyChoices && position?.result === 'ongoing'" class="response-section">
        <span class="eyebrow">{{ playerTurn ? '如何应对' : '对手可能的应对' }}</span>
        <p v-if="playerTurn && position.in_check" class="response-hint">当前被将军，必须先应将。</p>
        <p v-else-if="!analysis && analysisBusy" class="response-hint">正在分析当前局面…</p>
        <button v-if="!revealed && line.length" class="reveal-button" @click="showRecommendation">{{ playerTurn ? '显示推荐着法' : '查看对手参考应手' }}<span aria-hidden="true">＋</span></button>
        <div v-if="revealed && line.length" class="recommendation">
          <button v-if="playerTurn" class="reply-option" :class="{ previewing: annotation === 'response' }" :disabled="!canAdoptRecommendation" @mouseenter="previewRecommendation" @mouseleave="annotation = null" @focus="previewRecommendation" @blur="annotation = null" @click="adoptRecommendation">
            <span><strong>{{ lineLabel(0) }}</strong><small>皮卡鱼推荐 · 深度 {{ analysis?.depth }}</small></span><span v-if="analysis?.score" class="reply-score">{{ scoreOutcome(analysis) ?? scoreText(analysis.score) }}</span>
          </button>
          <div v-else class="recommendation-heading"><button class="recommended-move" @click="annotation = annotation === 'response' ? null : 'response'">{{ lineLabel(0) }} <span aria-hidden="true">↗</span></button><span>皮卡鱼推荐</span></div>
          <p v-if="!canPreviewOpponentVariation" class="muted">{{ guidance.forecast }}</p>
          <button v-if="!canPreviewOpponentVariation && step === null" class="text-action" @click="startLine">预演后续 {{ line.length }} 步 <span aria-hidden="true">→</span></button>
        </div>
      </section>
      <p v-else-if="position && position.result !== 'ongoing'" class="terminal-note">
        <template v-if="position.result === 'draw'">本局已结束。{{ position.reason === 'rule' ? '依据完整棋谱作出规则裁决。' : '' }}</template>
        <template v-else>棋局已结束，{{ position.result === 'red_win' ? '红' : '黑' }}棋获胜。</template>
      </p>
      <p v-if="lineError" class="error-message" role="alert">{{ lineError }}</p>
      <button v-if="historyPly !== null" class="text-action" @click="returnToPosition">回到当前局面 →</button>
    </div>
    <Teleport defer to="#game-footer">
      <span v-if="historyError" class="history-error" role="alert">{{ historyError }}</span>
      <button class="history-toggle" type="button" :disabled="!desktop || historyBusy" :aria-expanded="historyOpen" @click="setHistoryOpen(!historyOpen, true)">
        <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M4.5 2.5h8v11h-8zM3 5h2.5M3 8h2.5M3 11h2.5M7.5 5.5H10M7.5 8.5H10" />
        </svg>
        着法记录 <span>{{ moves.length }} 步</span>
      </button>
    </Teleport>
  </div>
</template>
<style scoped>
.study-content { display: flex; flex-direction: column; flex: 1; min-height: 0; padding: 2px 4px 0 0; }
.study-fixed { flex-shrink: 0; }
.study-scroll { flex: 1; min-height: 0; overflow-y: auto; padding-bottom: 12px; scrollbar-width: thin; scrollbar-color: #59694a55 transparent; }
button { border: 0; background: none; color: inherit; padding: 0; }
button:disabled { cursor: default; opacity: .4; }
.mode-switch { display: flex; margin-top: 14px; padding: 3px; border: 1px solid #b8a17144; border-radius: 6px; background: #10181155; }
.mode-switch button { flex: 1; padding: 6px; border-radius: 4px; color: #a7b19e; font-size: 12px; }
.mode-switch button:hover:not(:disabled) { color: #f1dbab; }
.mode-switch button[aria-pressed="true"] { background: #cbb27c24; color: #ecd2a0; opacity: 1; }
.match-actions { display: flex; justify-content: center; padding: 12px 0; }
.game-meta { display: flex; align-items: center; gap: 7px; color: #c9d0bf; font-size: 11px; }
.turn-dot { width: 5px; height: 5px; border-radius: 50%; background: #d5b77d; }
.game-setting { margin-left: auto; color: #919f8b; font-size: 10px; }
.undo-move { display: inline-flex; align-items: center; gap: 4px; flex-shrink: 0; padding: 3px 6px; border: 1px solid #b8a17155; border-radius: 3px; color: #dfc99d; font-size: 11px; }
.evaluation { height: 206px; padding: 12px 0 6px; display: flex; flex-direction: column; }
.evaluation-heading { display: flex; flex: 0 0 46px; align-items: center; justify-content: space-between; }
.eyebrow { display: inline-block; margin: 0; color: #91a087; font-size: 11px; font-weight: 400; letter-spacing: 1px; }
h2 { font-size: 17px; font-weight: 500; color: #e3e6dc; margin: 9px 0 0; }
.score { color: #d9c292; font-size: 30px; line-height: 1; font-weight: 300; font-variant-numeric: tabular-nums; }
.compare-button { width: 100%; margin-top: 12px; padding: 9px; border: 1px solid #b8a17166; border-radius: 4px; color: #dfc99d; font-size: 12px; }
.compare-button:hover { background: #cbb27c18; }
.explanation { padding: 16px 0 14px; border-bottom: 1px solid #c3d1b51a; }
.move-heading { display: flex; align-items: baseline; gap: 12px; }
.move-heading h2 { font: 23px "STSong", "SimSun", serif; letter-spacing: 1px; margin-top: 10px; }
p { font-size: 14px; color: #c1cbb6; line-height: 1.8; margin: 10px 0 0; }
p.muted { color: #90a087; font-size: 13px; margin-top: 7px; }
.text-action { display: inline-flex; align-items: center; gap: 8px; color: #cbb583; font-size: 12px; margin-top: 13px; }
.text-action:hover { color: #f0d39a; }
.response-section { padding: 14px 0; }
.response-hint { margin-top: 9px; }
.reveal-button { display: flex; width: 100%; justify-content: space-between; align-items: center; padding: 11px 14px; margin-top: 16px; background: #d7bd8914; border: 1px solid #b8a17155; border-radius: 4px; color: #dfc99d; font-size: 13px; }
.reveal-button:hover { background: #d7bd8922; border-color: #b8a17199; }
.recommendation { margin-top: 14px; }
.recommendation-heading { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.recommended-move { font-size: 16px; color: #dfc99d; }
.recommended-move span { font-size: 12px; margin-left: 5px; }
.recommendation-heading > span { font-size: 9px; color: #8e9d83; }
.recommendation p { font-size: 13px; color: #a7b29a; margin-top: 8px; }
.history-toggle { display: inline-flex; align-items: center; gap: 8px; padding: 3px 8px; border: 1px solid #b8a17155; border-radius: 3px; color: #dfc99d; font-size: 12px; line-height: 14px; }
.history-toggle span { color: #a9b59f; font-size: 11px; }
.history-toggle:hover:enabled, .history-toggle[aria-expanded="true"] { background: #d7bd8922; }
.history-error { color: #e8aa92; font-size: 11px; }
.error-message { padding: 10px 0; font-size: 11px; line-height: 1.8; color: #e8aa92; }
.error-message button { margin-left: 8px; color: #dfc99d; text-decoration: underline; }
.terminal-note { color: #cbb583; }
.reply-section { padding: 18px 0; border-bottom: 1px solid #c3d1b51a; }
.reply-heading { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; }
.reply-heading h2 { margin: 0; }
.reply-heading > span { color: #91a087; font-size: 11px; }
.reply-caption { font-size: 11px; color: #9eae95; line-height: 1.8; }
.reply-options { margin-top: 12px; }
.reply-option { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 6px 8px; width: 100%; padding: 12px; margin-top: 8px; text-align: left; border: 1px solid #b6c5a52b; border-radius: 4px; }
.reply-option:hover { background: #cbb27c0d; border-color: #cbb27c66; }
.reply-option:active:not(:disabled) { transform: none; }
.reply-option.previewing { border-color: #cbb27c; background: #cbb27c12; }
.reply-option strong { color: #ded3b5; font-size: 15px; font-weight: 500; }
.reply-option small { display: block; margin-top: 5px; color: #8e9f83; font-size: 10px; }
.reply-score { color: #d9c292; font-size: 19px; font-variant-numeric: tabular-nums; }
</style>
