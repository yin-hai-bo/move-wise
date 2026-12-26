<script setup lang="ts">
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import ChessBoard from "../components/ChessBoard.vue";
import { piecesFromFen, selectPiece } from "../chess/board";
import { scoreText } from "../chess/commentary";
import { chineseMove } from "../chess/notation";
import { checkAnswer, exerciseKey, isCorrect, readExercises, recordAttempt, saveExercises, type Answer, type Exercise } from "../chess/practice";
import type { PositionAnalysis } from "../types/game";

defineEmits<{ back: [] }>();
const items = ref<Exercise[]>([]);
const filter = ref("全部");
const error = ref("");
const current = ref<Exercise>();
const pending = ref<Exercise>();
const selected = ref<string | null>(null);
const busy = ref(false);
const answer = ref<Answer>();
const choice = ref(1);
const filters = ["全部", "未练习", "待巩固", "已答对"];
const shown = computed(() => items.value.filter(item => filter.value === "全部" ||
  (filter.value === "未练习" ? !item.attempts : item.lastCorrect === (filter.value === "已答对"))));
const options = computed(() => current.value && answer.value ? [current.value.original, answer.value, current.value.best] : []);
const frame = computed(() => options.value[choice.value]);

try { items.value = readExercises(); }
catch { error.value = "无法读取本地错题本。"; }

function update(list: Exercise[]) {
  saveExercises(list);
  items.value = list;
}

function remove(item: Exercise) {
  try {
    update(items.value.filter(entry => entry !== item));
    pending.value = undefined;
    error.value = "";
  } catch { error.value = "删除失败，请重试。"; }
}

function open(item?: Exercise) {
  if (busy.value) return;
  current.value = item;
  selected.value = null;
  answer.value = undefined;
  pending.value = undefined;
  error.value = "";
  choice.value = 1;
}

function select(square: string) {
  const item = current.value;
  if (!item || busy.value || answer.value) return;
  if (piecesFromFen(item.fen).some(piece => piece.square === square && piece.side === item.side)) {
    selected.value = selectPiece(square, selected.value, item.legal).selected;
    error.value = "";
  } else if (selected.value) void submit(selected.value + square);
}

async function submit(movement: string | null) {
  const item = current.value;
  if (!item || busy.value || answer.value) return;
  selected.value = null;
  if (!movement || !item.legal.includes(movement)) {
    error.value = "请走到合法位置。";
    return;
  }
  busy.value = true;
  error.value = "";
  try {
    const result = await checkAnswer(item, movement, (moves, move) =>
      invoke<PositionAnalysis>("practice_evaluate", { moves, movement: move }));
    const recorded = recordAttempt(item, isCorrect(item, result));
    update(items.value.map(entry => entry === item ? recorded : entry));
    current.value = recorded;
    answer.value = result;
  } catch (cause) {
    error.value = cause instanceof DOMException ? "练习记录无法保存，请检查本地存储。" : String(cause);
  } finally { busy.value = false; }
}

function label(move: Answer) {
  if (move.result === "draw") return "和棋";
  if (move.result !== "ongoing") return move.result === `${current.value?.side}_win` ? "胜利" : "失败";
  return move.score ? scoreText(move.score) : "暂无评分";
}
</script>

<template>
  <main class="practice">
    <header>
      <h1>错题本 <small>{{ items.length }} 题</small></h1>
      <button :disabled="busy" @click="current ? open() : $emit('back')">{{ current ? '返回错题本' : '返回首页' }}</button>
    </header>
    <p v-if="error" role="alert">{{ error }}</p>
    <template v-if="!current">
      <nav aria-label="练习状态">
        <button v-for="name in filters" :key="name" :aria-pressed="filter === name" @click="filter = name; pending = undefined">{{ name }}</button>
      </nav>
      <section v-if="!shown.length" class="empty">
        <h2>{{ items.length ? "没有符合条件的题目" : "还没有收藏错题" }}</h2>
        <p v-if="!items.length">在棋局中点击「分析整局」，再点击关键失误旁的「＋ 错题本」。</p>
      </section>
      <section v-else class="list" aria-label="收藏的局面">
        <article v-for="item in shown" :key="exerciseKey(item)">
          <div class="source">
            <strong>{{ item.source }} · 第 {{ item.moves.length + 1 }} 步</strong>
            <small>{{ item.side === 'red' ? '红方' : '黑方' }}走棋 · {{ item.grade }} · {{ new Date(item.created).toLocaleDateString() }} 收藏</small>
          </div>
          <div>
            <span>{{ !item.attempts ? '未练习' : item.lastCorrect ? '已答对' : '待巩固' }} · 答对 {{ item.correct }} / {{ item.attempts }} 次</span>
            <small v-if="item.lastAt">上次练习 {{ new Date(item.lastAt).toLocaleString() }}</small>
          </div>
          <template v-if="pending === item">
            <button class="danger" @click="remove(item)">确认删除记录</button><button @click="pending = undefined">取消</button>
          </template>
          <template v-else>
            <button class="accent" @click="open(item)">开始练习</button><button @click="pending = item">删除</button>
          </template>
        </article>
      </section>
    </template>
    <section v-else class="session">
      <ChessBoard :side="current.side" :fen="frame?.fen ?? current.fen" :last-move="frame?.movement"
        :selected="selected" :legal-moves="answer ? [] : current.legal" :interactive="!busy && !answer"
        @square-click="select" @piece-drop="submit" />
      <aside>
        <small>{{ current.source }} · 第 {{ current.moves.length + 1 }} 步</small>
        <h2>{{ current.side === 'red' ? '红方' : '黑方' }}走棋</h2>
        <p v-if="!answer" role="status">{{ busy ? '皮卡鱼正在验证你的走法…' : '请在棋盘上走出你认为最好的一步。落子后再查看答案。' }}</p>
        <template v-else>
          <h3 role="status">{{ current.lastCorrect ? '答对了' : '还可以走得更好' }}</h3>
          <p>{{ answer.movement === current.best.movement ? '你的走法与引擎首选相同。' : answer.movement === current.original.movement ? '你走出了原局的着法。' : current.lastCorrect ? '这步也符合判题标准。' : '试着对比推荐走法。' }}</p>
          <button v-for="(move, index) in options" :key="index" class="option" :aria-pressed="choice === index" @click="choice = index">
            <span>{{ ['原局', '本次', '推荐'][index] }}</span>
            <strong>{{ chineseMove(current.fen, move.movement) }}</strong>
            <span>{{ label(move) }}</span>
          </button>
          <p>点击切换落子后的局面。评分以练习方为准。</p>
          <button :aria-pressed="choice === -1" @click="choice = -1">查看起点</button>
          <button class="accent" @click="open(current)">再练一次</button>
        </template>
      </aside>
    </section>
  </main>
</template>

<style scoped>
.practice { height: var(--page-height); max-width: 1060px; margin: auto; padding: 24px 5% 32px; display: flex; flex-direction: column; gap: 20px; }
header, article, nav, .option { display: flex; align-items: center; gap: 12px; }
header, .option { justify-content: space-between; }
h1, h2 { margin: 0; font: 26px "STSong", "SimSun", serif; color: #e8d3ac; }
h1 small { margin-left: 8px; }
h2 { font-size: 23px; margin-top: 14px; }
h3 { color: #dfc99d; margin-bottom: 0; }
small, p { color: #a5b4a1; font: 12px/1.7 "Microsoft YaHei", sans-serif; }
button { background: transparent; color: #cfdbca; border: 1px solid #92a98a55; border-radius: 5px; font-size: 13px; padding: 8px 13px; }
button:hover:enabled, [aria-pressed="true"], .accent { background: #cbb27c20; border-color: #cbb27c; color: #ecd2a0; }
button:disabled { opacity: .5; }
.danger, [role="alert"] { color: #ef9985; }
.empty { margin: auto; text-align: center; }
.list, aside { overflow-y: auto; scrollbar-width: thin; }
article { border-bottom: 1px solid #b8a17133; padding: 18px 4px; font-size: 13px; }
article small { display: block; margin-top: 5px; }
article div { min-width: 180px; }
article .source { flex: 1; overflow-wrap: anywhere; }
.session { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 40px; }
.session > svg { height: 100%; min-height: 0; }
aside { padding-top: 20px; overflow-wrap: anywhere; }
.option { width: 100%; margin: 9px 0; padding: 13px; font-size: 14px; }
.option span { min-width: 48px; text-align: right; }
.option span:first-child { text-align: left; color: #aab9a3; }
aside .accent { margin-left: 10px; }
</style>
