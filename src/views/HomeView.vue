<script setup lang="ts">
import { nextTick, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import appIcon from "../../src-tauri/icons/128x128.png";
import { difficultyLevels, type Difficulty, type GameOptions, type Side } from "../types/game";
import SaveLibrary from "../components/SaveLibrary.vue";
import { saveSettings, settings, settingsReady } from "../settings";
const library = ref<InstanceType<typeof SaveLibrary>>();
const emit = defineEmits<{ practice: []; manuals: []; startGame: [options: GameOptions]; requestExit: []; requestSettings: [] }>();

const dialog = ref<HTMLDialogElement>();
const panel = ref<"new" | "load" | "about">("new");
const side = ref<Side>("red");
const difficulty = ref<Difficulty>("入门");
const error = ref("");
const githubUrl = "https://github.com/yin-hai-bo/move-wise";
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

async function openPanel(value: typeof panel.value) {
  if (value === "new") {
    await settingsReady;
    side.value = settings.value.playerSide;
    difficulty.value = settings.value.difficulty;
  }
  panel.value = value;
  error.value = "";
  await nextTick();
  dialog.value?.showModal();
}

function startGame() {
  settings.value.playerSide = side.value;
  settings.value.difficulty = difficulty.value;
  saveSettings();
  dialog.value?.close();
  emit("startGame", { side: side.value, difficulty: difficulty.value });
}

async function openGitHub(event: MouseEvent) {
  if (!isTauri()) return;
  event.preventDefault();
  error.value = "";
  try {
    await openUrl(githubUrl);
  } catch {
    error.value = "无法打开浏览器，请稍后重试。";
  }
}

</script>

<template>
  <main class="lobby">
    <section class="hero" aria-label="首页">
      <div class="hero-content">
        <nav class="actions" aria-label="主菜单">
          <button class="action primary" @click="openPanel('new')"><span class="action-icon" aria-hidden="true">＋</span><span class="action-label">开始新局<small>与 AI 切磋，探索每一步</small></span></button>
          <button class="action secondary" @click="openPanel('load')"><svg class="folder-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M3 7V5a1 1 0 0 1 1-1h6l2 3h8a1 1 0 0 1 1 1v11H3Z" /><path d="M3 10h18" /></svg><span class="action-label">加载存档<small>回到棋局，接着思考</small></span></button>
          <button class="action secondary" @click="emit('practice')">
            <svg class="folder-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
              <rect x="5" y="3" width="15" height="18" rx="2" /><path d="M3 7h4M3 12h4M3 17h4M10 3v10l3-2 3 2V3" />
            </svg>
            <span class="action-label">错题本<small>重走关键一步，检验你的判断</small></span>
          </button>
          <button class="action secondary" @click="emit('manuals')">
            <svg class="folder-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
              <path d="M12 5v16M12 5C9 2 5 3 3 4v15c3-1 6-1 9 2 3-3 6-3 9-2V4c-2-1-6-2-9 1Z" />
            </svg>
            <span class="action-label">名谱研习<small>研读经典，探索棋谱变着</small></span>
          </button>
          <div class="utility-actions">
            <button aria-haspopup="dialog" @click="emit('requestSettings')"><span aria-hidden="true">⚙︎</span> 设置</button>
            <span class="utility-divider" />
            <button @click="openPanel('about')"><span aria-hidden="true">ⓘ</span> 关于</button>
            <span class="utility-divider" />
            <button @click="emit('requestExit')"><span aria-hidden="true">⏻</span> 退出</button>
          </div>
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
            <g class="river" text-anchor="middle" dominant-baseline="central">
              <text transform="translate(120 280) rotate(-90)">楚</text>
              <text transform="translate(172 280) rotate(-90)">河</text>
              <text transform="translate(328 280) rotate(90)">界</text>
              <text transform="translate(380 280) rotate(90)">漢</text>
            </g>
            <path class="move-path" d="M406 410 H302" /><path class="move-tip" d="m312 403-12 7 12 7" /><circle class="move-target" cx="302" cy="410" r="18" />
            <g v-for="piece in pieces" :key="`${piece.x}-${piece.y}`" :transform="`translate(${42 + piece.x * 52}, ${46 + piece.y * 52})`" filter="url(#shadow)">
              <circle r="23" :fill="piece.red ? 'url(#piece-red)' : 'url(#piece-dark)'" :class="piece.red ? 'piece-red' : 'piece-dark'" /><circle r="19" fill="none" :class="piece.red ? 'piece-ring-red' : 'piece-ring-dark'" /><text text-anchor="middle" dominant-baseline="central" :class="piece.red ? 'piece-text-red' : 'piece-text-dark'">{{ piece.text }}</text>
            </g>
          </svg>
        </div>
      </div>
    </section>
    <dialog ref="dialog" @cancel="library?.busy && $event.preventDefault()" class="modal" aria-labelledby="panel-title">
      <button class="close-dialog" :disabled="library?.busy" aria-label="关闭弹窗" @click="dialog?.close()">×</button>
      <form v-if="panel === 'new'" @submit.prevent="startGame">
        <p class="eyebrow">A NEW PERSPECTIVE</p><h2 id="panel-title">开启一局新的思考</h2><p class="modal-description">选择先后手和对手水平。</p>
        <fieldset><legend>己方：</legend><div class="choices"><label v-for="option in [{ value: 'red', label: '执红 · 先手' }, { value: 'black', label: '执黑 · 后手' }]" :key="option.value" :class="{ selected: side === option.value }"><input v-model="side" type="radio" name="side" :value="option.value" />{{ option.label }}<span class="side-piece" :class="`side-piece-${option.value}`" aria-hidden="true">{{ option.value === 'red' ? '帅' : '将' }}</span></label></div></fieldset>
        <fieldset>
          <legend>对手：</legend>
          <div class="choices difficulty">
            <label v-for="(level, index) in difficultyLevels" :key="level" :class="{ selected: difficulty === level }">
              <input v-model="difficulty" type="radio" name="difficulty" :value="level" />
              <svg width="16" height="16" aria-hidden="true">
                <rect v-for="n in 3" :key="n" :x="(n - 1) * 6" :y="14 - n * 4" width="4" :height="n * 4" rx="1" fill="currentColor" :opacity="n <= index + 1 ? 1 : 0.2" />
              </svg>
              {{ level }}
            </label>
          </div>
        </fieldset>
        <button class="modal-primary start-game" autofocus>开始对弈 →</button>
      </form>
      <template v-else-if="panel === 'load'">
        <SaveLibrary ref="library" @load="emit('startGame', $event)" />
      </template>
      <template v-else-if="panel === 'about'">
        <div class="about-heading">
          <img :src="appIcon" alt="" width="64" height="64" />
          <div>
            <p class="eyebrow">ABOUT MOVEWISE</p>
            <h2 id="panel-title">弈知 <span class="version">v0.1.0</span></h2>
          </div>
        </div>
        <p class="about-slogan">Understand Every Move.</p><p class="modal-description">为每一个想下得更明白的人。<br />通过人机对弈、逐步分析与复盘，理解着法背后的思路，让每一局都成为下一次进步的起点。</p><p class="about-github"><a :href="githubUrl" target="_blank" rel="noopener noreferrer" @click="openGitHub">https://github.com/yin-hai-bo/move-wise</a></p><p v-if="error" class="development-note" role="alert">{{ error }}</p>
      </template>
    </dialog>
  </main>
</template>

<style scoped>
.about-heading { display: flex; align-items: center; gap: 16px; }
.about-heading img { display: block; flex-shrink: 0; }
.about-heading h2 { margin: 0; }
</style>
