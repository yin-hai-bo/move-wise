<script setup lang="ts">
import { onUnmounted, ref, watch } from "vue";
import { emitTo, listen } from "@tauri-apps/api/event";
import { moveHistoryEvents, type MoveHistory } from "../moveHistory";

const history = ref<MoveHistory>({ gameId: null, moves: [], marks: {}, selectedPly: null });
const historyList = ref<HTMLDivElement>();
const unlisten = listen<MoveHistory>(moveHistoryEvents.update, event => { history.value = event.payload; });
void unlisten.then(() => emitTo("main", moveHistoryEvents.ready));
onUnmounted(() => { void unlisten.then(stop => stop()); });

watch(() => history.value.moves.length, (length, previousLength) => {
  const list = historyList.value;
  if (list && length > previousLength) list.scrollTo({ top: list.scrollHeight });
}, { flush: "post" });

watch(() => history.value.selectedPly, ply => {
  if (ply !== null) historyList.value?.children[ply]?.scrollIntoView({ block: "nearest" });
}, { flush: "post" });

function review(ply: number) {
  void emitTo("main", moveHistoryEvents.review, { gameId: history.value.gameId, ply });
}

function close() {
  void emitTo("main", moveHistoryEvents.close);
}
</script>

<template>
  <main class="history-window" aria-labelledby="history-title" @keydown.esc="close">
    <header class="history-header">
      <h1 id="history-title">着法记录</h1>
      <span>{{ history.moves.length }} 步</span>
      <button type="button" aria-label="关闭着法记录" @click="close">×</button>
    </header>
    <div v-if="history.moves.length" ref="historyList" class="history-list">
      <button type="button" :aria-current="history.selectedPly === 0 || undefined" @click="review(0)">初始局面</button>
      <button v-for="(move, index) in history.moves" :key="index" type="button" :aria-current="history.selectedPly === index + 1 || undefined" @click="review(index + 1)">
        <span>{{ Math.floor(index / 2) + 1 }}. {{ index % 2 === 0 ? '红方' : '黑方' }}</span>
        <span v-if="history.marks[index + 1]" class="rating" :title="history.marks[index + 1].reason">
          {{ history.marks[index + 1].symbol }} {{ history.marks[index + 1].label }}
        </span>
        <span>{{ move }}</span>
      </button>
    </div>
    <p v-else>走棋后将在这里记录双方着法。</p>
  </main>
</template>

<style scoped>
:global(body:has(.history-window)) { min-width: 0; }
.history-window { height: 100svh; min-width: 0; display: flex; flex-direction: column; border: 1px solid #b8a17155; }
.history-header { display: flex; align-items: center; gap: 12px; padding: 8px 12px 8px 16px; border-bottom: 1px solid #c3d1b526; }
h1 { flex: 1; margin: 0; font-size: 14px; font-weight: 500; color: #dfc99d; }
.history-header span, p { color: #a9b59f; font-size: 12px; }
button { border: 0; border-radius: 3px; background: transparent; color: #dfc99d; }
.history-header button { width: 28px; height: 28px; font-size: 20px; line-height: 1; }
.history-list { min-height: 0; overflow-y: auto; padding: 8px 12px; scrollbar-width: thin; scrollbar-color: #59694a transparent; }
@media (prefers-reduced-motion: no-preference) {
  .history-list { scroll-behavior: smooth; }
}
.history-list button { display: flex; justify-content: space-between; width: 100%; padding: 9px 8px; font-size: 13px; }
.rating { color: #e4ae77; font-size: 12px; }
.history-list button > span:first-child { color: #a9b59f; }
button:hover, button[aria-current="true"] { background: #cbb27c26; }
button:focus-visible { outline-offset: -2px; }
p { margin: 16px; }
</style>
