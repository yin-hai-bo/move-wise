<script setup lang="ts">
import ChessBoard from "../components/ChessBoard.vue";
import type { GameOptions } from "../types/game";

defineProps<{ options: GameOptions }>();
defineEmits<{ back: [] }>();
</script>

<template>
  <main class="game-view">
    <div class="game-layout">
      <section class="board-area" aria-label="对弈棋盘">
        <div class="board-column">
          <ChessBoard :side="options.side" />
        </div>
      </section>

      <aside class="study-panel" aria-label="棋局与学习信息">
        <div class="position-heading"><p>NEW GAME</p><h1>新的棋局，<br /><span>新的可能。</span></h1></div>
        <section class="study-card" aria-labelledby="game-status-title">
          <div class="card-heading"><h2 id="game-status-title">当前棋局</h2><span class="round-label">第 1 回合</span></div>
          <div class="turn-indicator"><span />红方先行</div>
          <p class="card-description">{{ options.side === 'red' ? '你执红先手，对方执黑。' : '你执黑后手，对方执红先行。' }}</p>
          <div class="engine-status"><span />引擎尚未连接</div>
        </section>
        <section class="study-card moves-card" aria-labelledby="moves-title">
          <div class="card-heading"><h2 id="moves-title">着法记录</h2><span class="round-label">0 步</span></div>
          <div class="moves-empty"><span>棋</span><p>棋局已摆好，静候第一步。</p><small>走棋后将在这里记录双方着法</small></div>
        </section>
        <section class="coach-note"><span class="coach-mark">✧</span><div><h2>理解每一步</h2><p>走棋、引擎评分与着法讲解尚未接入，当前展示标准开局。</p></div></section>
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
