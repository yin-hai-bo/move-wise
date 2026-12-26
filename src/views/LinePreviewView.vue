<script setup lang="ts">
import { onUnmounted, ref } from "vue";
import { emitTo, listen } from "@tauri-apps/api/event";
import { linePreviewEvents, type Branch, type LinePreview } from "../linePreview";

const preview = ref<LinePreview>();
const unlisten = listen<LinePreview>(linePreviewEvents.update, event => { preview.value = event.payload; });
void unlisten.then(() => emitTo("main", linePreviewEvents.ready));
onUnmounted(() => { void unlisten.then(stop => stop()); });

function advance(delta: -1 | 1) {
  void emitTo("main", linePreviewEvents.advance, delta);
}

function select(value: Branch | "start") {
  void emitTo("main", linePreviewEvents.select, value);
}

function close() {
  void emitTo("main", linePreviewEvents.close);
}
</script>

<template>
  <main class="line-window" aria-labelledby="line-title" tabindex="-1" @keydown.esc="close">
    <header class="line-header">
      <h1 id="line-title">{{ preview?.comparison ? `第 ${preview.comparison.ply} 步 · 走法对比` : "参考变化预演" }}</h1>
      <button class="line-close" type="button" aria-label="返回原局面" title="返回原局面" @click="close">×</button>
    </header>
    <div v-if="preview" class="line-content">
      <template v-if="preview.comparison">
        <div class="branches" role="group" aria-label="选择变化">
          <button :aria-pressed="preview.comparison.branch === 'played'" @click="select('played')">
            实战<span>{{ preview.comparison.played }}</span>
          </button>
          <button :aria-pressed="preview.comparison.branch === 'recommended'" @click="select('recommended')">
            推荐<span>{{ preview.comparison.recommended }}</span>
          </button>
        </div>
        <p>{{ preview.comparison.branch === 'played' ? '仅首步来自棋谱，后续为引擎推演。' : '从同一局面按引擎首选推演。' }}</p>
      </template>
      <div class="line-controls">
        <button type="button" aria-label="预演上一步" :disabled="preview.step === 0" @click="advance(-1)">←</button>
        <span aria-live="polite">{{ preview.moves[preview.step - 1] ?? '起始局面' }} <small>{{ preview.step }} / {{ preview.moves.length }}</small></span>
        <button type="button" aria-label="预演下一步" :disabled="preview.step === preview.moves.length" @click="advance(1)">→</button>
      </div>
      <ol class="line-moves" aria-label="后续着法">
        <li v-for="(move, index) in preview.moves" :key="index" :aria-current="preview.step === index + 1 ? 'step' : undefined">
          {{ move }}
          <span v-if="preview.comparison?.hints[index]" class="hint">{{ preview.comparison.hints[index] }}</span>
        </li>
      </ol>
      <button v-if="preview.comparison" class="restart" :disabled="!preview.step" @click="select('start')">回到起点</button>
    </div>
  </main>
</template>

<style scoped>
:global(body:has(.line-window)) { min-width: 0; }
.line-window { height: 100svh; display: flex; flex-direction: column; border: 1px solid #b8a17155; }
.line-header { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 8px 12px 8px 16px; border-bottom: 1px solid #c3d1b526; }
h1 { margin: 0; font-size: 14px; font-weight: 500; color: #dfc99d; }
button { border: 0; border-radius: 3px; background: transparent; color: #dfc99d; }
button:hover:enabled { background: #cbb27c26; }
button:focus-visible { outline-offset: -2px; }
button:disabled { opacity: .4; cursor: default; }
.line-close { width: 28px; height: 28px; font-size: 20px; line-height: 1; }
.line-content { overflow-y: auto; padding: 12px 16px; }
.branches { display: flex; gap: 6px; }
.branches button { flex: 1; padding: 6px 2px; border: 1px solid #b8a17144; font-size: 12px; }
.branches button[aria-pressed="true"] { background: #cbb27c20; border-color: #cbb27c; }
.branches span { display: block; margin-top: 3px; font-size: 11px; color: #d4d9c9; }
p { margin: 8px 0 12px; font-size: 11px; color: #a9b59f; }
.hint { float: right; color: #e5ac79; font-size: 11px; }
.restart { margin-top: 8px; padding: 5px 8px; font-size: 12px; border: 1px solid #82957544; }
.line-controls { display: flex; align-items: center; justify-content: space-between; gap: 6px; text-align: center; font-size: 12px; color: #d4d9c9; }
.line-controls button { width: 29px; height: 27px; flex-shrink: 0; border: 1px solid #82957544; }
.line-controls small { display: block; color: #a9b59f; }
.line-moves { margin: 12px 0 0; padding: 8px 0 0; border-top: 1px solid #c3d1b526; list-style-position: inside; color: #a9b59f; font-size: 13px; }
.line-moves li { padding: 5px 8px; border-radius: 3px; }
.line-moves li[aria-current="step"] { background: #cbb27c26; color: #dfc99d; }
</style>
