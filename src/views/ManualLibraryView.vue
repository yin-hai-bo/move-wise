<script setup lang="ts">
import { computed, nextTick, ref, shallowRef, watch } from "vue";
import ChessBoard from "../components/ChessBoard.vue";
import { playMoveSound } from "../audio/feedback";
import { chooseVariation, mainLine, manualMoveSound, parseManual, type ManualGame, type ManualNode } from "../chess/manual";
import games from "../data/meihuapu.json";

defineEmits<{ back: [] }>();
const chapters = [...new Set(games.map(game => game.chapter))].map(name => ({
  name, games: games.filter(game => game.chapter === name),
}));
const game = shallowRef<ManualGame>();
const line = shallowRef<ManualNode[]>([]);
const primary = shallowRef<ManualNode[]>([]);
const step = ref(0);
const error = ref("");
const page = ref<HTMLElement>();
const moves = ref<HTMLElement>();
const current = computed(() => line.value[step.value]);
const fork = computed(() => line.value.findIndex((node, i) => node !== primary.value[i]));
const nextMove = computed(() => line.value[step.value + 1]);

function open(record: ManualGame) {
  error.value = "";
  try {
    primary.value = mainLine(parseManual(record));
    line.value = primary.value;
    step.value = 0;
    game.value = record;
  } catch {
    error.value = "无法读取此局棋谱。";
  }
}

function jump(index: number) {
  step.value = Math.max(0, Math.min(index, line.value.length - 1));
}

function choose(node: ManualNode) {
  if (node !== nextMove.value) line.value = chooseVariation(line.value, step.value, node);
  jump(step.value + 1);
}

function returnToMainLine() {
  const index = fork.value;
  line.value = primary.value;
  jump(index < 0 ? step.value : Math.min(step.value, index - 1));
}

watch(current, (node, previous) => {
  const sound = manualMoveSound(previous, node);
  if (sound) playMoveSound(sound);
});

watch([step, line], async () => {
  await nextTick();
  moves.value?.querySelector('[aria-current="step"]')?.scrollIntoView({ block: "nearest" });
  if (game.value && !page.value?.contains(document.activeElement)) page.value?.focus({ preventScroll: true });
});
</script>

<template>
  <main ref="page" class="manuals" tabindex="-1" @keydown.left.prevent="game && jump(step - 1)" @keydown.right.prevent="game && jump(step + 1)">
    <header>
      <div>
        <small>名谱研习 · 清代 王再越</small>
        <h1>《梅花谱》</h1>
      </div>
      <button @click="game ? game = undefined : $emit('back')">{{ game ? '返回目录' : '返回首页' }}</button>
    </header>
    <p v-if="error" role="alert">{{ error }}</p>
    <template v-if="!game">
      <p class="description">六章 · {{ games.length }} 局 · 收录原谱着法与变着</p>
      <div class="catalog" aria-label="梅花谱目录">
        <section v-for="chapter in chapters" :key="chapter.name" class="chapter">
          <h2>{{ chapter.name }} <small>{{ chapter.games.length }} 局</small></h2>
          <button v-for="record in chapter.games" :key="record.title" class="record" @click="open(record)">
            <span>{{ record.title }}</span><span aria-hidden="true">›</span>
          </button>
        </section>
      </div>
      <small class="source">棋谱来源：engineXQ 古谱库（公共领域历史着法）。本版暂未收录人工评注。</small>
    </template>
    <section v-else-if="current" class="session">
      <div class="board-panel">
        <ChessBoard side="red" :fen="current.fen" :last-move="current.movement || undefined"
          :selected="null" :legal-moves="[]" :interactive="false" />
        <div class="controls" aria-label="棋谱回放">
          <button :disabled="step === 0" @click="jump(0)">起始</button>
          <button :disabled="step === 0" @click="jump(step - 1)">← 上一步</button>
          <span aria-live="polite">{{ step }} / {{ line.length - 1 }} 步</span>
          <button :disabled="!nextMove" @click="jump(step + 1)">下一步 →</button>
          <button :disabled="!nextMove" @click="jump(line.length - 1)">末着</button>
        </div>
      </div>
      <aside class="detail">
        <div class="heading">
          <small>{{ game.chapter }} · 主线{{ game.result === '1-0' ? '红胜' : game.result === '0-1' ? '黑胜' : '和棋' }}</small>
          <h2>{{ game.title }}</h2>
        </div>
        <section class="annotation" aria-label="当前着法评注">
          <h3>{{ current.notation }} · 评注</h3>
          <p>{{ current.comment || '暂无人工评注。' }}</p>
        </section>
        <section class="variations" aria-label="后续着法">
          <div class="section-heading">
            <h3>{{ current.children.length > 1 ? '选择变着' : '后续着法' }}</h3>
            <button v-if="fork >= 0" @click="returnToMainLine">返回主线</button>
          </div>
          <div v-if="current.children.length" class="choices-list">
            <button v-for="(child, index) in current.children" :key="index" :aria-pressed="nextMove === child" @click="choose(child)">
              <span>{{ child.notation }}</span><small>{{ index === 0 ? '主着' : `变着 ${index}` }}</small>
            </button>
          </div>
          <p v-else>此变化已结束。</p>
        </section>
        <div class="section-heading"><h3>着法记录</h3><small>{{ fork < 0 ? '主线' : '变着' }}</small></div>
        <div ref="moves" class="move-list" aria-label="着法记录">
          <button v-for="(node, index) in line" :key="index" :aria-current="index === step ? 'step' : undefined" @click="jump(index)">
            <small>{{ index || '—' }}</small><span>{{ node.notation }}</span><small v-if="node.children.length > 1">{{ node.children.length - 1 }} 变</small>
          </button>
        </div>
      </aside>
    </section>
  </main>
</template>

<style scoped>
.manuals { height: var(--page-height); max-width: 1120px; margin: auto; padding: 22px 4% 24px; display: flex; flex-direction: column; gap: 16px; }
header, .section-heading, .controls { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
h1, h2, h3, p { margin: 0; }
h1 { font: 28px/1.5 "STSong", "SimSun", serif; color: #e8d3ac; }
h2 { font-size: 17px; line-height: 1.6; font-weight: 500; color: #e8d3ac; }
h3 { font-size: 13px; font-weight: 500; color: #dfc99d; }
small, p { color: #a5b4a1; font-size: 12px; line-height: 1.6; }
[role="alert"] { color: #ef9985; }
button { background: transparent; border: 1px solid #92a98a55; border-radius: 5px; color: #cfdbca; font-size: 13px; padding: 7px 12px; }
button:hover:enabled, button[aria-current="step"], button[aria-pressed="true"] { background: #cbb27c20; border-color: #cbb27c; color: #ecd2a0; }
button:disabled { opacity: .4; cursor: default; }
.catalog { flex: 1; min-height: 0; overflow: auto; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); align-content: start; align-items: start; gap: 18px; scrollbar-width: thin; }
.chapter { border: 1px solid #82957544; border-radius: 6px; padding: 13px 16px; }
.chapter h2 { display: flex; align-items: center; justify-content: space-between; margin-bottom: 6px; }
.record { width: 100%; display: flex; justify-content: space-between; text-align: left; border-color: transparent; border-bottom-color: #82957526; }
.record:last-child { border-bottom-color: transparent; }
.source { color: #829575; }
.session { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(260px, 340px); gap: 24px; }
.board-panel { min-width: 0; min-height: 0; display: flex; flex-direction: column; align-items: center; gap: 12px; }
.board-panel > svg { flex: 1; min-height: 0; max-height: 100%; width: 100%; }
.controls { justify-content: center; flex-wrap: wrap; width: 100%; }
.controls span { font-size: 13px; color: #dfc99d; min-width: 90px; text-align: center; }
.detail { min-height: 0; display: flex; flex-direction: column; gap: 14px; overflow: auto; }
.heading, .annotation, .variations { padding-bottom: 12px; border-bottom: 1px solid #82957544; }
.annotation p { margin-top: 6px; white-space: pre-wrap; }
.variations p { margin-top: 6px; }
.choices-list { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; margin-top: 8px; max-height: 148px; overflow: auto; }
.choices-list button { display: flex; flex-direction: column; align-items: flex-start; text-align: left; gap: 3px; }
.move-list { flex: 1; min-height: 130px; overflow: auto; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); align-content: start; gap: 5px; scrollbar-width: thin; }
.move-list button { display: flex; align-items: center; text-align: left; gap: 5px; padding: 6px; border-color: transparent; }
.move-list button:first-child { grid-column: 1 / -1; }
.move-list button[aria-current="step"] { border-color: #cbb27c; }
.move-list button small { flex-shrink: 0; }
.move-list button small:first-child { min-width: 16px; }
.move-list button span { flex: 1; }
@media (max-width: 760px) {
  .manuals { height: auto; min-height: var(--page-height); }
  .catalog, .session { grid-template-columns: 1fr; }
  .board-panel > svg { max-height: 65svh; }
  .move-list { max-height: 280px; }
}
</style>
