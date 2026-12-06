<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import ChessBoard from "../components/ChessBoard.vue";
import { piecesFromFen, selectPiece, START_FEN } from "../chess/board";
import { playDeniedSound } from "../audio/feedback";
import type { GameOptions, GameSnapshot } from "../types/game";

const props = defineProps<{ options: GameOptions }>();
defineEmits<{ back: [] }>();
const snapshot = ref<GameSnapshot | null>(null);
const selected = ref<string | null>(null);
const busy = ref(true);
const error = ref("");
let active = true;

const canPlay = computed(() => !busy.value && snapshot.value?.result === "ongoing" && snapshot.value.turn === props.options.side);
const lastMove = computed(() => snapshot.value?.moves[snapshot.value.moves.length - 1]);
const turnText = computed(() => {
  if (!snapshot.value) return busy.value ? "正在准备棋局…" : "棋局未连接";
  if (snapshot.value.result !== "ongoing") {
    return { red_win: "红方胜", black_win: "黑方胜", draw: "和棋" }[snapshot.value.result];
  }
  return `${snapshot.value.turn === "red" ? "红方" : "黑方"}行棋${snapshot.value.in_check ? " · 将军" : ""}`;
});

async function engineTurn() {
  const state = snapshot.value;
  if (!active || !state || state.result !== "ongoing" || state.turn === props.options.side) return;
  busy.value = true;
  error.value = "";
  try {
    const next = await invoke<GameSnapshot>("game_engine_move", { gameId: state.game_id, revision: state.revision });
    if (active) snapshot.value = next;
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
    snapshot.value = state;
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
  error.value = "";
  try {
    const next = await invoke<GameSnapshot>("game_make_move", { gameId: state.game_id, revision: state.revision, movement });
    if (active) {
      snapshot.value = next;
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
          <ChessBoard :side="options.side" :fen="snapshot?.fen ?? START_FEN" :selected="selected" :legal-moves="snapshot?.legal_moves ?? []" :interactive="canPlay" :last-move="lastMove" @square-click="selectSquare" @piece-drop="dropPiece" />
        </div>
      </section>

      <aside class="study-panel" aria-label="棋局与学习信息">
        <div class="position-heading"><p>NEW GAME</p><h1>新的棋局，<br /><span>新的可能。</span></h1></div>
        <section class="study-card" aria-labelledby="game-status-title">
          <div class="card-heading"><h2 id="game-status-title">当前棋局</h2><span class="round-label">第 {{ Math.floor((snapshot?.moves.length ?? 0) / 2) + 1 }} 回合</span></div>
          <div class="turn-indicator" aria-live="polite"><span />{{ turnText }}</div>
          <p class="card-description">你执{{ options.side === 'red' ? '红' : '黑' }}，{{ options.difficulty }}难度。{{ canPlay ? '请选择棋子，再点击高亮落点。' : snapshot?.result === 'ongoing' ? busy ? '皮卡鱼正在思考…' : '引擎应手暂未完成，请重试。' : '' }}</p>
          <div class="engine-status" :class="{ connected: snapshot && !error }"><span />{{ error ? '引擎连接异常' : snapshot ? busy && snapshot.turn !== options.side && snapshot.result === 'ongoing' ? '皮卡鱼正在思考…' : '皮卡鱼已就绪' : busy ? '正在准备棋局…' : '引擎未连接' }}</div>
          <p v-if="error" class="game-error" role="alert">{{ error }}</p>
          <button v-if="error && !busy && (!snapshot || snapshot.result === 'ongoing' && snapshot.turn !== options.side)" class="retry-engine" @click="snapshot ? engineTurn() : startGame()">重试连接</button>
        </section>
        <section class="study-card moves-card" aria-labelledby="moves-title">
          <div class="card-heading"><h2 id="moves-title">着法记录</h2><span class="round-label">{{ snapshot?.moves.length ?? 0 }} 步</span></div>
          <ol v-if="snapshot?.moves.length" class="move-list"><li v-for="(move, index) in snapshot.moves" :key="index"><span>{{ index % 2 === 0 ? '红方' : '黑方' }}</span>{{ move.slice(0, 2) }} → {{ move.slice(2) }}</li></ol>
          <div v-else class="moves-empty"><span>棋</span><p>棋局已摆好，静候第一步。</p><small>走棋后将在这里记录双方着法</small></div>
        </section>
        <section class="coach-note"><span class="coach-mark">✧</span><div><h2>理解每一步</h2><p>与皮卡鱼对弈，在实践中积累。评分与着法讲解将在后续开放。</p></div></section>
        <button class="back-home" @click="$emit('back')">← 返回首页</button>
      </aside>
    </div>
  </main>
</template>

<style scoped>
.game-view { min-height: var(--page-height); padding: 22px 36px 16px; }
.back-home { align-self: flex-end; margin-top: auto; padding: 10px 14px; color: #bdc7b7; border: 1px solid #41513f; border-radius: 5px; background: #1b2a22; font-size: 12px; }
.back-home:hover { border-color: #c9ae7c; color: #e0c695; }
.game-layout { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 38px; max-width: 1120px; margin: 20px auto; }
.board-area { display: flex; align-items: flex-start; justify-content: center; min-width: 0; }
.board-column { width: min(100%, calc((var(--page-height) - 250px) * .9)); max-width: 540px; }
.study-panel { display: flex; flex-direction: column; gap: 12px; }
.position-heading p { color: #baa375; font-size: 9px; letter-spacing: 3px; margin: 0 0 12px; }
.position-heading h1 { font: 29px/1.5 "STSong", "SimSun", serif; letter-spacing: 2px; margin: 0; }
.position-heading h1 span { color: #d5bd92; }
.study-card { padding: 20px; background: #1b2b2280; border: 1px solid #c3d1b51a; border-radius: 7px; }
.card-heading { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
.card-heading h2, .coach-note h2 { font-size: 13px; font-weight: 500; letter-spacing: 1px; margin: 0; }
.round-label { font-size: 10px; color: #96a38e; }
.turn-indicator { display: flex; align-items: center; gap: 8px; font-size: 13px; margin-top: 23px; color: #ddc69f; }
.turn-indicator > span { width: 6px; height: 6px; border-radius: 50%; background: #d4ae6c; box-shadow: 0 0 10px #d4ae6c33; }
.card-description { color: #9da992; font-size: 11px; line-height: 1.8; margin: 11px 0 18px; }
.engine-status { display: flex; align-items: center; gap: 7px; padding-top: 12px; border-top: 1px solid #c3d1b512; color: #8c9886; font-size: 10px; }
.engine-status > span { width: 5px; height: 5px; background: #7a8574; border-radius: 50%; }
.engine-status.connected > span { background: #a6bb7e; }
.game-error { color: #e8aa92; font-size: 11px; line-height: 1.8; margin: 12px 0 0; }
.retry-engine { margin-top: 10px; padding: 6px 10px; color: #ddc69f; border: 1px solid #41513f; border-radius: 4px; background: #1b2a22; font-size: 11px; }
.move-list { padding: 0; margin: 16px 0 0; list-style: none; max-height: 160px; overflow-y: auto; }
.move-list li { display: flex; justify-content: space-between; padding: 9px 0; color: #d5bd92; font-size: 12px; border-top: 1px solid #c3d1b512; }
.move-list li span { color: #9da992; }
.moves-empty { text-align: center; padding: 22px 0 9px; }
.moves-empty > span { display: inline-grid; place-items: center; color: #a08f68; border: 1px solid #7b805344; width: 37px; height: 37px; border-radius: 50%; font: 22px "KaiTi", serif; }
.moves-empty p { font-size: 11px; color: #b2bea6; margin: 14px 0 7px; }
.moves-empty small { color: #8f9d85; font-size: 10px; }
.coach-note { display: flex; gap: 10px; padding: 4px 3px; }
.coach-mark { color: #c8ae7e; font-size: 25px; line-height: 1; }
.coach-note h2 { color: #c8b58f; font-size: 12px; }
.coach-note p { color: #91a087; font-size: 11px; line-height: 1.9; margin: 8px 0 0; }
@media (max-width: 900px) { .game-view { padding: 20px 24px 16px; } .game-layout { grid-template-columns: minmax(0, 1fr) 230px; gap: 24px; } .study-card { padding: 16px; } }
@media (max-width: 620px) { .game-view { padding: 18px; } .game-layout { grid-template-columns: 1fr; gap: 25px; } .board-column { width: 100%; } .study-panel { padding: 0; } .position-heading { display: none; } }
</style>
