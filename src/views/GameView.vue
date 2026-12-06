<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import ChessBoard from "../components/ChessBoard.vue";
import StudyPanel from "../components/StudyPanel.vue";
import { piecesFromFen, selectPiece, START_FEN } from "../chess/board";
import { playDeniedSound } from "../audio/feedback";
import type { BoardPreview, GameOptions, GameSnapshot, PositionAnalysis } from "../types/game";

const props = defineProps<{ options: GameOptions }>();
defineEmits<{ back: [] }>();
const snapshot = ref<GameSnapshot | null>(null);
const positions = ref<GameSnapshot[]>([]);
const analyses = ref<PositionAnalysis[]>([]);
const analysisBusy = ref(false);
const analysisError = ref("");
let analysisRequest = 0;
const preview = ref<BoardPreview | null>(null);
const selected = ref<string | null>(null);
const busy = ref(true);
const error = ref("");
let active = true;

const canPlay = computed(() => (!preview.value || preview.value.readOnly === false) && !busy.value && snapshot.value?.result === "ongoing" && snapshot.value.turn === props.options.side);
const lastMove = computed(() => snapshot.value?.moves[snapshot.value.moves.length - 1]);
const turnText = computed(() => {
  if (!snapshot.value) return busy.value ? "正在准备棋局…" : "棋局未连接";
  if (snapshot.value.result !== "ongoing") {
    return { red_win: "红方胜", black_win: "黑方胜", draw: "和棋" }[snapshot.value.result];
  }
  return `${snapshot.value.turn === "red" ? "红方" : "黑方"}行棋${snapshot.value.in_check ? " · 将军" : ""}`;
});

function acceptSnapshot(state: GameSnapshot) {
  analysisRequest++;
  analysisBusy.value = false;
  analysisError.value = "";
  snapshot.value = state;
  positions.value.push(state);
}

async function requestAnalysis(revision: number) {
  const state = snapshot.value;
  if (!active || !state) return;
  const request = ++analysisRequest;
  analysisError.value = "";
  if (analyses.value.some(item => item.revision === revision)) { analysisBusy.value = false; return; }
  analysisBusy.value = true;
  try {
    const result = await invoke<PositionAnalysis[]>("game_analyze", { gameId: state.game_id, revision });
    if (active && request === analysisRequest && snapshot.value?.game_id === state.game_id) {
      analyses.value = [...analyses.value.filter(old => !result.some(item => item.revision === old.revision)), ...result];
    }
  } catch (cause) {
    if (active && request === analysisRequest) analysisError.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (active && request === analysisRequest) analysisBusy.value = false;
  }
}

function showPreview(position: BoardPreview | null) {
  selected.value = null;
  preview.value = position;
}

async function engineTurn() {
  const state = snapshot.value;
  if (!active || !state || state.result !== "ongoing" || state.turn === props.options.side) return;
  busy.value = true;
  error.value = "";
  try {
    const next = await invoke<GameSnapshot>("game_engine_move", { gameId: state.game_id, revision: state.revision });
    if (active) acceptSnapshot(next);
  } catch (cause) {
    if (active) error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (active) busy.value = false;
  }
}

async function startGame() {
  busy.value = true;
  error.value = "";
  try {
    if (!isTauri()) throw new Error("请在桌面应用中开始对局，网页预览无法连接本地引擎。");
    const state = await invoke<GameSnapshot>("game_new", { playerSide: props.options.side, difficulty: props.options.difficulty });
    if (!active) {
      void invoke("game_end", { gameId: state.game_id }).catch(() => {});
      return;
    }
    positions.value = [];
    analyses.value = [];
    acceptSnapshot(state);
    await engineTurn();
  } catch (cause) {
    if (active) error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (active) busy.value = false;
  }
}
onMounted(startGame);
onUnmounted(() => {
  active = false;
  if (snapshot.value) void invoke("game_end", { gameId: snapshot.value.game_id }).catch(() => {});
});

async function selectSquare(square: string) {
  const state = snapshot.value;
  if (!canPlay.value || !state) return;
  const piece = piecesFromFen(state.fen).find(piece => piece.square === square);
  if (piece?.side === props.options.side) {
    const selection = selectPiece(square, selected.value, state.legal_moves);
    if (selection.denied) {
      void playDeniedSound();
      return;
    }
    selected.value = selection.selected;
    error.value = "";
    return;
  }
  if (!selected.value) return;
  const movement = selected.value + square;
  if (!state.legal_moves.includes(movement)) {
    error.value = "这一步不合法，请选择高亮的落点。";
    return;
  }
  await makeMove(movement);
}

async function dropPiece(movement: string | null) {
  if (!canPlay.value) return;
  selected.value = null;
  if (!movement) {
    void playDeniedSound();
    return;
  }
  await makeMove(movement);
}

async function makeMove(movement: string) {
  const state = snapshot.value;
  if (!canPlay.value || !state || !state.legal_moves.includes(movement)) return;
  busy.value = true;
  analysisRequest++;
  analysisBusy.value = false;
  analysisError.value = "";
  error.value = "";
  try {
    const next = await invoke<GameSnapshot>("game_make_move", { gameId: state.game_id, revision: state.revision, movement });
    if (active) {
      acceptSnapshot(next);
      selected.value = null;
      await engineTurn();
    }
  } catch (cause) {
    if (active) error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (active) busy.value = false;
  }
}
</script>

<template>
  <main class="game-view">
    <div class="game-layout">
      <section class="board-area" aria-label="对弈棋盘">
        <div class="board-column">
          <div v-if="preview?.label" class="board-preview-label" aria-live="polite">{{ preview.label }}<span>{{ preview.readOnly === false ? '可继续行棋' : '仅供查看' }}</span></div>
          <ChessBoard :side="preview?.side ?? options.side" :fen="preview?.fen ?? snapshot?.fen ?? START_FEN" :selected="selected" :legal-moves="canPlay ? snapshot?.legal_moves ?? [] : []" :interactive="canPlay" :last-move="preview ? preview.lastMove : lastMove" :annotation-move="preview?.arrow" :marked-squares="preview?.marks" @square-click="selectSquare" @piece-drop="dropPiece" />
        </div>
      </section>

      <aside class="study-panel" aria-label="棋局与学习信息">
        <StudyPanel :options="options" :snapshot="snapshot" :positions="positions" :analyses="analyses" :analysis-busy="analysisBusy" :analysis-error="analysisError" :busy="busy" :error="error" :status="turnText" @preview="showPreview" @analyze="requestAnalysis" @retry="snapshot ? engineTurn() : startGame()" />
        <button class="back-home" @click="$emit('back')">← 返回首页</button>
      </aside>
    </div>
  </main>
</template>

<style scoped>
.game-view { min-height: var(--page-height); padding: 22px 36px 16px; }
.game-layout { display: grid; grid-template-columns: minmax(0, 1fr) 320px; gap: 38px; max-width: 1120px; margin: 20px auto; }
.board-area { display: flex; align-items: flex-start; justify-content: center; min-width: 0; }
.board-column { position: relative; width: min(100%, calc((var(--page-height) - 250px) * .9)); max-width: 540px; }
.board-preview-label { position: absolute; left: 0; right: 0; top: -26px; display: flex; justify-content: space-between; font-size: 10px; color: #d5bd92; }
.board-preview-label span { color: #93a18b; }
.study-panel { display: flex; flex-direction: column; gap: 16px; height: calc(var(--page-height) - 96px); min-height: 0; }
.back-home { align-self: flex-end; flex-shrink: 0; margin-top: auto; padding: 10px 14px; color: #bdc7b7; border: 1px solid #41513f; border-radius: 5px; background: #1b2a22; font-size: 12px; }
.back-home:hover { border-color: #c9ae7c; color: #e0c695; }
@media (max-width: 900px) { .game-view { padding: 20px 24px 16px; } .game-layout { grid-template-columns: minmax(0, 1fr) 280px; gap: 24px; } }
@media (max-width: 620px) { .game-view { padding: 18px; } .game-layout { grid-template-columns: 1fr; gap: 25px; } .board-column { width: 100%; } .study-panel { height: auto; } }
</style>
