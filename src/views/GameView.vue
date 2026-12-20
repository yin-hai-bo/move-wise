<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import GameFiles from "../components/GameFiles.vue";
import ChessBoard from "../components/ChessBoard.vue";
import FinishEffect from "../components/FinishEffect.vue";
import StudyPanel from "../components/StudyPanel.vue";
import { replyArrows, finishReason, type FinishReason, moveSound, piecesFromFen, selectPiece, START_FEN } from "../chess/board";
import { computerAction, undoSteps } from "../chess/playMode";
import { playDeniedSound, playMoveSound } from "../audio/feedback";
import type { BoardPreview, EngineReplies, GameOptions, LoadedGame, GameSnapshot, PositionAnalysis } from "../types/game";

const props = defineProps<{ options: GameOptions }>();
const emit = defineEmits<{ back: [] }>();
const files = ref<InstanceType<typeof GameFiles>>();
const board = ref<InstanceType<typeof ChessBoard>>();
const options = ref<GameOptions>(props.options);
const matchMode = ref(false);
const reviewing = computed(() => !!options.value.loaded?.review);
const selectedPosition = computed(() => positions.value[studyPanel.value?.historyPly ?? snapshot.value?.revision ?? 0]);
const snapshot = ref<GameSnapshot | null>(null);
const finish = ref<FinishReason | null>(null);

const studyPanel = ref<InstanceType<typeof StudyPanel>>();
defineExpose({ exit: () => {
  studyPanel.value?.cancelLinePreview();
  return files.value?.leave("exit");
} });
const positions = ref<GameSnapshot[]>([]);
const analyses = ref<PositionAnalysis[]>([]);
const candidates = ref<EngineReplies | null>(null);
const arrows = computed(() => {
  const replies = candidates.value;
  const state = snapshot.value;
  if (matchMode.value || !replies || !state || busy.value || reviewing.value || state.result !== "ongoing" ||
      state.turn === options.value.side || replies.game_id !== state.game_id || replies.revision !== state.revision ||
      (preview.value && preview.value.readOnly !== false)) return [];
  return replyArrows(replies.choices.map(choice => choice.movement), options.value.side);
});
const analysisBusy = ref(false);
const analysisError = ref("");
let analysisRequest = 0;
const preview = ref<BoardPreview | null>(null);
const selected = ref<string | null>(null);
const busy = ref(true);
const error = ref("");
let active = true;

const canPlay = computed(() => !reviewing.value && (!matchMode.value || snapshot.value?.turn === options.value.side) && (!preview.value || preview.value.readOnly === false) && !busy.value && snapshot.value?.result === "ongoing");
const lastMove = computed(() => snapshot.value?.moves[snapshot.value.moves.length - 1]);
const turnText = computed(() => {
  if (!snapshot.value) return busy.value ? "正在准备棋局…" : "棋局未连接";
  if (snapshot.value.result !== "ongoing") {
    return { red_win: "红方胜", black_win: "黑方胜", draw: "和棋" }[snapshot.value.result];
  }
  return `${snapshot.value.turn === "red" ? "红方" : "黑方"}行棋${snapshot.value.in_check ? " · 将军" : ""}`;
});

function acceptSnapshot(state: GameSnapshot, direction: "forward" | "undo" = "forward") {
  const sound = moveSound(snapshot.value, state, direction);
  if (sound) playMoveSound(sound);
  finish.value = finishReason(snapshot.value, state);
  candidates.value = null;
  analysisRequest++;
  analysisBusy.value = false;
  analysisError.value = "";
  snapshot.value = state;
  selected.value = null;
  positions.value.push(state);
}

function mergeAnalysis(items: PositionAnalysis[]) {
  if (!active || items.some(item => item.game_id !== snapshot.value?.game_id)) return;
  analyses.value = [...analyses.value.filter(old => !items.some(item => item.revision === old.revision)), ...items];
}

async function requestAnalysis(revision: number) {
  const state = snapshot.value;
  if (!active || !state) return;
  const request = ++analysisRequest;
  analysisError.value = "";
  if (revision <= loadedThrough || analyses.value.some(item => item.revision === revision)) { analysisBusy.value = false; return; }
  analysisBusy.value = true;
  try {
    const result = await invoke<PositionAnalysis[]>("game_analyze", { gameId: state.game_id, revision });
    if (active && request === analysisRequest && snapshot.value?.game_id === state.game_id) {
      mergeAnalysis(result);
    }
  } catch (cause) {
    if (active && request === analysisRequest) analysisError.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (active && request === analysisRequest) analysisBusy.value = false;
  }
}

function showPreview(position: BoardPreview | null) {
  if (position) finish.value = null;
  selected.value = null;
  preview.value = position;
}

async function animateMove(movement: string) {
  preview.value = null;
  selected.value = movement.slice(0, 2);
  await board.value?.animateMove(movement);
}

async function computerTurn(afterUndo = false) {
  const state = snapshot.value;
  if (!active || reviewing.value || !state) return;
  const action = computerAction(state, matchMode.value, afterUndo);
  if (!action) return;
  busy.value = true;
  error.value = "";
  candidates.value = null;
  try {
    if (action === "move") {
      const next = await invoke<GameSnapshot>("game_engine_move", { gameId: state.game_id, revision: state.revision });
      if (active) await animateMove(next.moves[next.revision - 1]!);
      if (active) acceptSnapshot(next);
      return;
    }
    const result = await invoke<EngineReplies>("game_engine_candidates", { gameId: state.game_id, revision: state.revision });
    if (active && snapshot.value?.game_id === result.game_id && snapshot.value.revision === result.revision) candidates.value = result;
  } catch (cause) {
    if (active) error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (active) busy.value = false;
  }
}

function changeMode(match: boolean) {
  if (busy.value || reviewing.value || match === matchMode.value) return;
  matchMode.value = match;
  selected.value = null;
  void computerTurn();
}

async function chooseReply(movement: string) {
  const state = snapshot.value;
  if (matchMode.value || busy.value || !state || !candidates.value?.choices.some(choice => choice.movement === movement)) return;
  busy.value = true;
  error.value = "";
  try {
    const next = await invoke<GameSnapshot>("game_choose_engine_move", { gameId: state.game_id, revision: state.revision, movement });
    if (active) await animateMove(movement);
    if (active) acceptSnapshot(next);
  } catch (cause) {
    if (active) error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (active) busy.value = false;
  }
}

async function undoMove() {
  const state = snapshot.value;
  if (reviewing.value || busy.value || !state || state.revision === 0) return;
  busy.value = true;
  analysisRequest++;
  analysisBusy.value = false;
  analysisError.value = "";
  error.value = "";
  try {
    const steps = undoSteps(state, matchMode.value);
    for (let index = 0; index < steps; index++) {
      const current = snapshot.value!;
      const next = await invoke<GameSnapshot>("game_undo_move", { gameId: current.game_id, revision: current.revision });
      const move = current.moves[current.revision - 1]!;
      if (active) await animateMove(move.slice(2) + move.slice(0, 2));
      if (!active) {
        void invoke("game_end", { gameId: next.game_id }).catch(() => {});
        return;
      }
      positions.value = positions.value.filter(position => position.revision < next.revision).map(position => ({ ...position, game_id: next.game_id }));
      loadedThrough = Math.min(loadedThrough, next.revision);
      analyses.value = analyses.value.filter(analysis => analysis.revision <= next.revision).map(analysis => ({ ...analysis, game_id: next.game_id }));
      preview.value = null;
      selected.value = null;
      acceptSnapshot(next, "undo");
    }
    if (!matchMode.value) await computerTurn(true);
  } catch (cause) {
    if (active) error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (active) busy.value = false;
  }
}

function retryGame() {
  if (!snapshot.value) return startGame();
  return computerTurn();
}

async function startGame() {
  busy.value = true;
  error.value = "";
  try {
    if (!isTauri()) throw new Error("请在桌面应用中开始对局，网页预览无法连接本地引擎。");
    const state = await invoke<GameSnapshot>("game_new", { playerSide: options.value.side, difficulty: options.value.difficulty });
    if (!active) {
      void invoke("game_end", { gameId: state.game_id }).catch(() => {});
      return;
    }
    positions.value = [];
    loadedThrough = -1;
    analyses.value = [];
    acceptSnapshot(state);
    await computerTurn();
  } catch (cause) {
    if (active) error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (active) busy.value = false;
  }
}
let loadedThrough = -1;
async function restore(loaded: LoadedGame) {
  matchMode.value = false;
  const state = loaded.history[loaded.history.length - 1];
  options.value = { side: state.player_side, difficulty: loaded.difficulty ?? "入门", loaded };
  positions.value = loaded.history.slice(0, -1);
  loadedThrough = state.revision;
  analyses.value = loaded.analyses;
  preview.value = null;
  error.value = loaded.unknown ? "原难度无法识别，请在续弈时重新选择。" : "";
  acceptSnapshot(state);
  busy.value = false;
  if (!loaded.review) await computerTurn();
}
onMounted(() => props.options.loaded ? restore(props.options.loaded) : startGame());
onUnmounted(() => {
  active = false;
  if (snapshot.value) void invoke("game_end", { gameId: snapshot.value.game_id }).catch(() => {});
});

async function selectSquare(square: string) {
  const state = snapshot.value;
  if (!canPlay.value || !state) return;
  const piece = piecesFromFen(state.fen).find(piece => piece.square === square);
  if (piece?.side === state.turn) {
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
    void playDeniedSound();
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
  await makeMove(movement, true);
}

async function makeMove(movement: string, dragged = false) {
  const state = snapshot.value;
  if (!canPlay.value || !state || !state.legal_moves.includes(movement)) return;
  busy.value = true;
  analysisRequest++;
  analysisBusy.value = false;
  analysisError.value = "";
  error.value = "";
  try {
    const next = await invoke<GameSnapshot>("game_make_move", { gameId: state.game_id, revision: state.revision, movement });
    if (active && !dragged) await animateMove(movement);
    if (active) {
      acceptSnapshot(next);
      selected.value = null;
      await computerTurn();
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
        <div v-if="preview?.label" class="board-preview-label" aria-live="polite">{{ preview.label }}<span>{{ preview.readOnly === false ? '可继续行棋' : '仅供查看' }}</span></div>
        <ChessBoard ref="board" :side="preview?.side ?? options.side" :move-side="snapshot?.turn ?? options.side" :fen="preview?.fen ?? snapshot?.fen ?? START_FEN" :selected="selected" :legal-moves="canPlay ? snapshot?.legal_moves ?? [] : []" :interactive="canPlay" :last-move="preview ? preview.lastMove : lastMove" :annotation-move="arrows.length ? undefined : preview?.arrow" :marked-squares="preview?.marks" @square-click="selectSquare" @piece-drop="dropPiece">
          <g pointer-events="none" aria-hidden="true">
            <g v-for="(arrow, index) in arrows" :key="arrow.move"
              :opacity="preview?.arrow && preview.arrow !== arrow.move ? 0.28 : 1"
              :fill="['#16675e', '#315a99', '#90451d'][index]">
              <path :transform="arrow.transform" :d="arrow.path" stroke="#fff1d4" stroke-width="1" />
              <circle :cx="arrow.x" :cy="arrow.y" r="9" stroke="#fff1d4" stroke-width="1.5" />
              <text :x="arrow.x" :y="arrow.y" text-anchor="middle" dominant-baseline="central" fill="white" font-size="13" font-weight="bold">{{ index + 1 }}</text>
            </g>
          </g>
          <FinishEffect v-if="finish" :reason="finish" @done="finish = null" />
        </ChessBoard>
        <div id="board-evaluation" />
      </section>

      <aside class="study-panel" aria-label="棋局与学习信息">
        <StudyPanel ref="studyPanel" :match-mode="matchMode" @change-mode="changeMode" :review="reviewing" :options="options" :snapshot="snapshot" :positions="positions" :analyses="analyses" :candidates="candidates" :analysis-busy="analysisBusy" :analysis-error="analysisError" :busy="busy" :error="error" :status="turnText" @preview="showPreview" @analyze="requestAnalysis" @analyzed="mergeAnalysis([$event])" @choose-reply="chooseReply" @make-move="makeMove" @undo="undoMove" @retry="retryGame">
          <template #score-action>
            <button class="return-home" @click="files?.leave('home')">
              <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M6 2.5H3v11h3M6 8h7.5m-3-3 3 3-3 3" />
              </svg>
              退出对弈
            </button>
          </template>
        </StudyPanel>
      </aside>
    </div>
  </main>
  <footer id="game-footer" class="game-footer">
    <GameFiles ref="files" :key="options.loaded?.history[0].game_id" :options="options" :snapshot="snapshot"
      :selected="selectedPosition" :busy="busy" @resume="restore" @back="emit('back')" />
  </footer>
</template>

<style scoped>
.game-view { height: calc(var(--page-height) - 36px); padding: 22px 36px 16px; display: flex; }
.game-footer { height: 36px; display: flex; justify-content: flex-end; align-items: flex-start; gap: 8px; padding-inline: 36px; }
.game-layout { display: grid; grid-template-columns: minmax(0, 1fr) 320px; gap: 38px; width: 100%; min-height: 0; max-width: 1120px; margin: 0px; }
.board-area { position: relative; display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(0, 1fr) auto; justify-self: center; width: 100%; max-width: 540px; min-width: 0; min-height: 0; }
.board-area > .playing-board { height: 100%; min-height: 0; }
.board-preview-label { position: absolute; left: 0; right: 0; top: -26px; display: flex; justify-content: space-between; font-size: 10px; color: #d5bd92; }
.board-preview-label span { color: #93a18b; }
.study-panel { display: flex; flex-direction: column; min-height: 0; }
.return-home { display: inline-flex; align-items: center; gap: 4px; padding: 2px 8px; border: 1px solid #b8a17155; border-radius: 3px; background: transparent; color: #dfc99d; font-size: 12px; line-height: 14px; white-space: nowrap; }
.return-home:hover { background: #d7bd8914; }
@media (max-width: 900px) { .game-view { padding: 20px 24px 16px; } .game-layout { grid-template-columns: minmax(0, 1fr) 280px; gap: 24px; } }
@media (max-width: 620px) { .game-view { height: auto; padding: 18px; } .game-layout { grid-template-columns: 1fr; gap: 25px; } .board-area { grid-template-rows: auto auto; } .board-area > .playing-board { height: auto; } }
</style>
