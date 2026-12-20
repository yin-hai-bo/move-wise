<script setup lang="ts">
import { ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import DebugPanel from "./DebugPanel.vue";
import SettingsDialog from "./SettingsDialog.vue";

defineProps<{ debug: boolean }>();
const debugging = ref(false);
const settings = ref<InstanceType<typeof SettingsDialog>>();
const desktop = isTauri();
defineEmits<{ requestClose: [] }>();
const error = ref("");

async function windowAction(action: "minimize" | "startDragging") {
  if (!desktop) return;
  error.value = "";
  try {
    await getCurrentWindow()[action]();
  } catch {
    error.value = "窗口操作失败，请重试。";
  }
}

function dragWindow(event: MouseEvent) {
  if (event.button !== 0 || event.detail !== 1) return;
  if ((event.target as HTMLElement).closest("button")) return;
  void windowAction("startDragging");
}
</script>

<template>
  <header class="window-titlebar" @mousedown="dragWindow" @dblclick.prevent>
    <div class="window-title"><span class="window-title-text"><span class="window-title-chinese">弈知</span><span class="window-title-english">MOVE WISE</span></span></div>
    <button v-if="debug" class="debug-button" @click="debugging = true">开发调试</button>
    <span v-if="error" class="window-error" role="alert">{{ error }}</span>
    <div class="window-controls">
      <button class="window-button" aria-label="设置" title="设置" aria-haspopup="dialog" @click="settings?.show()">
        <svg width="17" height="17" viewBox="0 0 24 24" stroke-linejoin="round" aria-hidden="true">
          <path style="stroke-width: 1.7" d="M10 2h4l.6 2.5 2.1 1.2 2.5-.7 2 3.5-1.9 1.8v3.4l1.9 1.8-2 3.5-2.5-.7-2.1 1.2L14 22h-4l-.6-2.5-2.1-1.2-2.5.7-2-3.5 1.9-1.8v-3.4L2.8 8.5l2-3.5 2.5.7 2.1-1.2Z" />
          <circle cx="12" cy="12" r="3.5" stroke-width="1.7" />
        </svg>
      </button>
      <button class="window-button" aria-label="最小化窗口" title="最小化" :disabled="!desktop" @click="windowAction('minimize')">
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M1 6.5h10" /></svg>
      </button>
      <button class="window-button close-window" aria-label="关闭窗口" title="关闭" @click="$emit('requestClose')">
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="m1.5 1.5 9 9m0-9-9 9" /></svg>
      </button>
    </div>
  </header>
  <SettingsDialog ref="settings" />
  <DebugPanel v-if="debug && debugging" @close="debugging = false" />
</template>

<style scoped>
.window-titlebar { position: sticky; top: 0; z-index: 50; height: var(--titlebar-height); display: flex; align-items: center; padding: 0 12px 0 24px; background: transparent; user-select: none; }
.window-title { display: flex; align-items: center; pointer-events: none; }
.window-title-text { display: flex; align-items: flex-end; gap: 10px; line-height: 1; }
.window-title-chinese { color: #d5bd92; font-size: 17px; font-weight: 500; letter-spacing: 3px; }
.window-title-english { padding-bottom: 1px; font-size: 9px; letter-spacing: 1.8px; color: #778574; }
.debug-button { margin-left: 16px; padding: 3px 9px; border: 1px solid #b8a17155; border-radius: 4px; color: #dfc99d; background: transparent; font-size: 12px; }
.debug-button:hover { background: #d7bd8914; }
.window-error { margin-left: auto; color: #e8aa92; font-size: 11px; }
.window-controls { display: flex; align-items: center; gap: 4px; margin-left: auto; }
.window-button { display: grid; place-items: center; width: 36px; height: 30px; padding: 0; border: 0; border-radius: 5px; background: transparent; color: #95a38d; }
.window-button svg { stroke: currentColor; stroke-width: 1.1; fill: none; }
.window-button:hover:enabled { color: #e8d2aa; background: #cad6b414; }
.window-button.close-window:hover:enabled { color: #fff; background: #b6443b; }
.window-button:active:enabled { transform: none; }
.window-button:focus-visible { outline-offset: -4px; }
.window-button:disabled { opacity: .45; cursor: default; }
</style>
