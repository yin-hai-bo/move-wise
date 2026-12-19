<script setup lang="ts">
import { onUnmounted, ref } from "vue";
import { emitTo, listen } from "@tauri-apps/api/event";
import { linePreviewEvents, type LinePreview } from "../linePreview";

const preview = ref<LinePreview>();
const unlisten = listen<LinePreview>(linePreviewEvents.update, event => { preview.value = event.payload; });
void unlisten.then(() => emitTo("main", linePreviewEvents.ready));
onUnmounted(() => { void unlisten.then(stop => stop()); });

function advance(delta: -1 | 1) {
  void emitTo("main", linePreviewEvents.advance, delta);
}

function close() {
  void emitTo("main", linePreviewEvents.close);
}
</script>

<template>
  <main class="line-window" aria-labelledby="line-title" tabindex="-1" @keydown.esc="close">
    <header class="line-header">
      <h1 id="line-title">参考变化预演</h1>
      <button class="line-close" type="button" aria-label="返回原局面" title="返回原局面" @click="close">×</button>
    </header>
    <div v-if="preview" class="line-content">
      <div class="line-controls">
        <button type="button" aria-label="预演上一步" :disabled="preview.step === 0" @click="advance(-1)">←</button>
        <span aria-live="polite">{{ preview.moves[preview.step - 1] ?? '起始局面' }} <small>{{ preview.step }} / {{ preview.moves.length }}</small></span>
        <button type="button" aria-label="预演下一步" :disabled="preview.step === preview.moves.length" @click="advance(1)">→</button>
      </div>
      <ol class="line-moves" aria-label="后续着法">
        <li v-for="(move, index) in preview.moves" :key="index" :aria-current="preview.step === index + 1 ? 'step' : undefined">
          {{ move }}
        </li>
      </ol>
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
.line-controls { display: flex; align-items: center; justify-content: space-between; gap: 6px; text-align: center; font-size: 12px; color: #d4d9c9; }
.line-controls button { width: 29px; height: 27px; flex-shrink: 0; border: 1px solid #82957544; }
.line-controls small { display: block; color: #a9b59f; }
.line-moves { margin: 12px 0 0; padding: 8px 0 0; border-top: 1px solid #c3d1b526; list-style-position: inside; color: #a9b59f; font-size: 13px; }
.line-moves li { padding: 5px 8px; border-radius: 3px; }
.line-moves li[aria-current="step"] { background: #cbb27c26; color: #dfc99d; }
</style>
