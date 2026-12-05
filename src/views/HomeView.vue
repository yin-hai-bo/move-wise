<script setup lang="ts">
import { ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

const dialog = ref<HTMLDialogElement>();
const panel = ref<"new" | "load" | "about" | "exit">("new");
const side = ref("red");
const difficulty = ref("入门");
const error = ref("");
// 《百局象棋谱》七星聚会，初始局面，红先；谱载首着：炮二平四 (77 → 57)。
// 来源：https://www.xiangqiqipu.com/Category/View-4467.html
// DhtmlXQ_binit: 7999999949999999699977999931528540999999509942999999994738175899
// 坐标从黑方底线左上角 (0, 0) 起，x 向右、y 向下。
const pieces = [
  { x: 7, y: 9, text: "俥", red: true },
  { x: 4, y: 9, text: "帥", red: true },
  { x: 6, y: 9, text: "俥", red: true },
  { x: 7, y: 7, text: "炮", red: true },
  { x: 3, y: 1, text: "兵", red: true },
  { x: 5, y: 2, text: "兵", red: true },
  { x: 8, y: 5, text: "兵", red: true },
  { x: 4, y: 0, text: "車", red: false },
  { x: 5, y: 0, text: "將", red: false },
  { x: 4, y: 2, text: "象", red: false },
  { x: 4, y: 7, text: "卒", red: false },
  { x: 3, y: 8, text: "卒", red: false },
  { x: 1, y: 7, text: "卒", red: false },
  { x: 5, y: 8, text: "卒", red: false },
];

function openPanel(value: typeof panel.value) {
  panel.value = value;
  error.value = "";
  dialog.value?.showModal();
}

async function exitApp() {
  if (!isTauri()) {
    error.value = "当前为网页预览，请关闭浏览器标签页退出。";
    return;
  }
  try {
    await getCurrentWindow().close();
  } catch {
    error.value = "暂时无法退出，请使用窗口关闭按钮。";
  }
}
</script>

<template>
  <main class="lobby">
    <header class="header">
      <div class="brand"><span class="brand-seal">弈</span><span class="brand-name">弈知 <span>MOVEWISE</span></span></div>
      <span class="header-caption">你的私人象棋教练</span>
    </header>
    <section class="hero" aria-labelledby="hero-title">
      <div class="hero-content">
        <p class="eyebrow"><span /> AI XIANGQI COACH</p>
        <h1 id="hero-title">落子有据。<br /><span>每一步，都更懂。</span></h1>
        <p class="intro">与 AI 对弈，在复盘中进阶。<br />看懂一招的得失，也看见下一步的可能。</p>
        <nav class="actions" aria-label="主菜单">
          <button class="action primary" @click="openPanel('new')"><span class="action-icon" aria-hidden="true">＋</span><span class="action-label">开始新局<small>与 AI 切磋，探索每一步</small></span><span class="action-arrow" aria-hidden="true">↗</span></button>
          <button class="action secondary" @click="openPanel('load')"><svg class="folder-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M3 7V5a1 1 0 0 1 1-1h6l2 3h8a1 1 0 0 1 1 1v11H3Z" /><path d="M3 10h18" /></svg><span class="action-label">加载存档<small>回到棋局，接着思考</small></span><span class="action-arrow" aria-hidden="true">→</span></button>
          <div class="utility-actions"><button @click="openPanel('about')"><span aria-hidden="true">ⓘ</span> 关于弈知</button><span class="utility-divider" /><button @click="openPanel('exit')"><span aria-hidden="true">⏻</span> 退出</button></div>
        </nav>
      </div>
      <div class="artwork" role="img" aria-label="《百局象棋谱》七星聚会初始局面，红先，箭头示意谱载首着炮二平四">
        <div class="orbit orbit-one" /><div class="orbit orbit-two" />
        <div class="board-wrap">
          <svg class="chessboard" viewBox="0 0 500 560">
            <defs>
              <radialGradient id="piece-dark"><stop stop-color="#38443f" /><stop offset="1" stop-color="#1b2521" /></radialGradient>
              <radialGradient id="piece-red"><stop stop-color="#f1d5a0" /><stop offset="1" stop-color="#bda06d" /></radialGradient>
              <filter id="shadow" x="-50%" y="-50%" width="200%" height="220%"><feDropShadow dx="0" dy="7" stdDeviation="5" flood-opacity=".5" /></filter>
            </defs>
            <rect x="12" y="12" width="476" height="536" rx="7" class="board-edge" />
            <g class="board-lines">
              <path v-for="row in 10" :key="`h${row}`" :d="`M 42 ${46 + (row - 1) * 52} H 458`" />
              <path v-for="col in 9" :key="`v${col}`" :d="`M ${42 + (col - 1) * 52} 46 V 254 M ${42 + (col - 1) * 52} 306 V 514`" />
              <path d="M42 254V306 M458 254V306 M198 46L302 150 M302 46L198 150 M198 410L302 514 M302 410L198 514" /><rect x="36" y="40" width="428" height="480" fill="none" />
            </g>
            <g class="river"><text x="125" y="289">楚 河</text><text x="325" y="289">漢 界</text></g>
            <path class="move-path" d="M406 410 H302" /><path class="move-tip" d="m312 403-12 7 12 7" /><circle class="move-target" cx="302" cy="410" r="18" />
            <g v-for="piece in pieces" :key="`${piece.x}-${piece.y}`" :transform="`translate(${42 + piece.x * 52}, ${46 + piece.y * 52})`" filter="url(#shadow)">
              <circle r="23" :fill="piece.red ? 'url(#piece-red)' : 'url(#piece-dark)'" :class="piece.red ? 'piece-red' : 'piece-dark'" /><circle r="19" fill="none" :class="piece.red ? 'piece-ring-red' : 'piece-ring-dark'" /><text text-anchor="middle" dominant-baseline="central" :class="piece.red ? 'piece-text-red' : 'piece-text-dark'">{{ piece.text }}</text>
            </g>
          </svg>
        </div>
        <div class="art-caption"><span class="caption-line" /> 七星聚会 · 红先 <span>《百局象棋谱》 · 首着：炮二平四</span></div>
      </div>
    </section>
    <footer class="footer"><span>UNDERSTAND EVERY MOVE.</span><span>弈知 <i /> v0.1.0</span></footer>
    <dialog ref="dialog" class="modal" aria-labelledby="panel-title" @click="($event.target === dialog) && dialog?.close()">
      <button class="close-dialog" aria-label="关闭弹窗" @click="dialog?.close()">×</button>
      <template v-if="panel === 'new'">
        <p class="eyebrow">A NEW PERSPECTIVE</p><h2 id="panel-title">开启一局新的思考</h2><p class="modal-description">选择你的执棋方与陪练难度。</p>
        <fieldset><legend>执棋方</legend><div class="choices"><label v-for="option in [{ value: 'red', label: '执红 · 先手' }, { value: 'black', label: '执黑 · 后手' }]" :key="option.value" :class="{ selected: side === option.value }"><input v-model="side" type="radio" name="side" :value="option.value" />{{ option.label }}</label></div></fieldset>
        <fieldset><legend>陪练难度</legend><div class="choices"><label v-for="level in ['入门', '进阶', '挑战']" :key="level" :class="{ selected: difficulty === level }"><input v-model="difficulty" type="radio" name="difficulty" :value="level" />{{ level }}</label></div></fieldset>
        <p class="development-note">对弈功能尚未接入，当前可预览新局设置。</p><button class="modal-primary" disabled>开始对弈 · 敬请期待</button>
      </template>
      <template v-else-if="panel === 'load'">
        <p class="eyebrow">CONTINUE YOUR JOURNEY</p><h2 id="panel-title">回到你的棋局</h2><div class="empty-state"><span>棋</span><h3>让每一局思考，都有迹可循</h3><p>存档功能将在对局功能接入后开放。<br />届时可在这里继续对局、回看与复盘。</p></div>
      </template>
      <template v-else-if="panel === 'about'">
        <p class="eyebrow">ABOUT MOVEWISE</p><h2 id="panel-title">弈知 <span class="version">v0.1.0</span></h2><p class="about-slogan">Understand Every Move.</p><p class="modal-description">为每一个想下得更明白的人。<br />通过人机对弈、逐步分析与复盘，理解着法背后的思路，让每一局都成为下一次进步的起点。</p><div class="about-tags"><span>人机对弈</span><span>着法解析</span><span>复盘学习</span></div>
      </template>
      <template v-else>
        <p class="eyebrow">UNTIL THE NEXT MOVE</p><h2 id="panel-title">暂别棋盘？</h2><p class="modal-description">休息一下，下次再续新的思考。</p><p v-if="error" role="alert" class="development-note">{{ error }}</p><div class="exit-actions"><button class="modal-secondary" @click="dialog?.close()">再留一会</button><button class="modal-primary" @click="exitApp">退出弈知</button></div>
      </template>
    </dialog>
  </main>
</template>
