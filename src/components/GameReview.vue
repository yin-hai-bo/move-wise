<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { addExercise, makeExercise } from "../chess/practice";
import { invoke } from "@tauri-apps/api/core";
import { analyzeGame, matchingPosition, reviewMarks, topMistakes, type Mistake } from "../chess/gameReview";
import type { GameSnapshot, PositionAnalysis } from "../types/game";

const props = defineProps<{
  source?: string; game: GameSnapshot; moves: string[]; analyses: PositionAnalysis[]; loadedThrough: number;
  busy: boolean; selected: number | null;
}>();
const emit = defineEmits<{ running: [value: boolean]; analyzed: [item: PositionAnalysis]; review: [ply: number] }>();
const side = ref(props.game.player_side);
const results = ref<Mistake[] | null>(null);
const marks = computed(() => reviewMarks(results.value ?? []));
const shown = computed(() => topMistakes(results.value ?? [], side.value));
const regular = new Map<number, PositionAnalysis>();
const deep = new Map<number, PositionAnalysis>();
defineExpose({ marks, verified: (ply: number) => results.value ? deep.get(ply) : undefined });
const progress = ref({ phase: "", done: 0, total: 0 });
const error = ref("");
const running = ref(false);
const cancelling = ref(false);
let controller: AbortController | undefined;

const collected = ref(new Set<number>());
const collectionError = ref("");

async function collect(ply: number) {
  collectionError.value = "";
  try {
    const status = await invoke<{ name: string | null }>("game_status");
    const exercise = makeExercise(deep.get(ply - 1)!, deep.get(ply)!, status.name || props.source || "未命名棋局", marks.value[ply].label);
    addExercise(exercise);
    collected.value.add(ply);
  } catch {
    collectionError.value = "未能保存错题，请检查本地存储后重试。";
  }
}

async function start() {
  if (running.value || props.busy) return;
  const game = props.game;
  controller = new AbortController();
  const { signal } = controller;
  running.value = true;
  emit("running", true);
  error.value = "";
  // PGN annotations don't identify their search budget.
  for (const item of props.analyses) {
    if (item.revision > props.loadedThrough) regular.set(item.revision, item);
  }
  try {
    results.value = await analyzeGame(game, regular, deep, async (revision, verify) => {
      const [item] = await invoke<PositionAnalysis[]>("game_analyze", {
        gameId: game.game_id, revision, reviewDeep: verify,
      });
      if (!signal.aborted && !verify && item && matchingPosition(game, item, revision)) emit("analyzed", item);
      return item;
    }, (phase, done, total) => { progress.value = { phase, done, total }; }, signal);
  } catch (cause) {
    if (!signal.aborted) error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    running.value = false;
    emit("running", false);
  }
}

async function cancel() {
  if (!controller || !running.value || cancelling.value) return;
  cancelling.value = true;
  controller.abort();
  try {
    await invoke("game_cancel_analysis", { gameId: props.game.game_id });
  } catch {
    // The aborted loop will stop when the current search returns.
  } finally {
    cancelling.value = false;
  }
}

onBeforeUnmount(() => {
  if (running.value) {
    void cancel();
    emit("running", false);
  }
});
</script>

<template>
  <section class="game-review" aria-label="整局分析">
    <div class="review-heading">
      <strong>{{ results ? "关键失误" : "整局分析" }}</strong>
      <div v-if="results" role="group" aria-label="查看哪一方的失误">
        <button :aria-pressed="side === 'red'" @click="side = 'red'">红方</button>
        <button :aria-pressed="side === 'black'" @click="side = 'black'">黑方</button>
      </div>
      <button v-else-if="running" :disabled="cancelling" @click="cancel">{{ cancelling ? "正在取消…" : "取消" }}</button>
      <button v-else :disabled="busy || cancelling" @click="start">{{ progress.total ? "继续分析" : "分析整局" }}</button>
    </div>
    <template v-if="results">
      <p v-if="!shown.length">复核后未发现{{ side === 'red' ? '红方' : '黑方' }}的明显失误。</p>
      <template v-else>
        <p>按复核结果排序，点击回到落子前。</p>
        <div v-for="item in shown" :key="item.ply" class="mistake-row">
          <button class="mistake" :disabled="busy" :aria-current="selected === item.ply - 1 || undefined" @click="emit('review', item.ply - 1)">
            <span>第 {{ item.ply }} 步 · {{ moves[item.ply - 1] }}</span>
            <span>{{ marks[item.ply].symbol }} {{ marks[item.ply].label }}<small>{{ item.reason }}</small></span>
          </button>
          <button class="collect" :disabled="collected.has(item.ply)" :aria-label="`第 ${item.ply} 步加入错题本`" @click="collect(item.ply)">
            {{ collected.has(item.ply) ? "已收藏" : "＋ 错题本" }}
          </button>
        </div>
        <p v-if="collectionError" role="alert">{{ collectionError }}</p>
      </template>
    </template>
    <template v-else-if="progress.total">
      <p role="status">{{ running ? progress.phase : "已暂停" }} · {{ progress.done }} / {{ progress.total }}</p>
      <progress :value="progress.done" :max="progress.total" :aria-label="progress.phase" />
    </template>
    <p v-else>逐步评分并复核关键失误，每方最多列出三步。</p>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
.game-review { padding: 15px 0; border-bottom: 1px solid #c3d1b526; }
.review-heading, .mistake { display: flex; align-items: center; justify-content: space-between; }
strong { font-size: 15px; color: #e3e6dc; font-weight: 500; }
button { color: #dfc99d; background: transparent; border: 1px solid #b8a17155; border-radius: 4px; padding: 5px 9px; font-size: 12px; }
button + button { margin-left: 4px; }
button:disabled { opacity: .5; cursor: default; }
button:hover:not(:disabled), [aria-pressed="true"], [aria-current] { background: #cbb27c20; border-color: #cbb27c; }
p { margin: 8px 0 0; color: #a0af96; font-size: 12px; line-height: 1.6; }
.mistake-row { display: flex; margin-top: 7px; }
.mistake { flex: 1; padding: 8px 6px; gap: 4px; }
.collect { padding: 4px; font-size: 11px; }
.mistake span:last-child { text-align: right; }
.mistake small { display: block; margin-top: 3px; color: #b8c3ab; font-size: 11px; }
.mistake span:last-child, [role="alert"] { color: #e09483; }
progress { width: 100%; height: 6px; accent-color: #cbb27c; }
</style>
