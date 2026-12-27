<script setup lang="ts">
import AiSettings from "./AiSettings.vue";
import { ref, watchSyncEffect } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { applySoundSettings, playVolumePreview } from "../audio/feedback";

import { loading, saveSettings as save, settings, settingsError as error } from "../settings";

const dialog = ref<HTMLDialogElement>();
type Page = "appearance" | "sound" | "ai";
const page = ref<Page>("appearance");
const aiVisited = ref(false);
const desktop = isTauri();
const pages: { id: Page; label: string }[] = [
  { id: "appearance", label: "外观" },
  { id: "sound", label: "音效" },
  ...(desktop ? [{ id: "ai" as const, label: "AI" }] : []),
];
const fonts = ref<string[]>();
const loadingFonts = ref(false);
const fontError = ref("");

watchSyncEffect(() => applySoundSettings(loading.value ? { soundEnabled: false, soundVolume: 0 } : settings.value));
watchSyncEffect(() => {
  const font = settings.value.pieceFont;
  document.documentElement.style.setProperty("--piece-font", font ? `"${CSS.escape(font)}", var(--default-piece-font)` : "");
});

async function show() {
  dialog.value?.showModal();
  if (!isTauri() || loadingFonts.value || fonts.value !== undefined) return;
  loadingFonts.value = true;
  fontError.value = "";
  try {
    fonts.value = await invoke<string[]>("piece_fonts");
    fonts.value.sort((a, b) => a.localeCompare(b, "zh-CN"));
    if (!fonts.value.includes(settings.value.pieceFont)) settings.value.pieceFont = "";
  } catch {
    fontError.value = "无法读取系统字体，请重新打开设置再试。";
  } finally {
    loadingFonts.value = false;
  }
}

function selectPage(value: Page) {
  page.value = value;
  if (value === "ai") aiVisited.value = true;
}

function navigateTabs(event: KeyboardEvent) {
  if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
  event.preventDefault();
  const current = pages.findIndex(item => item.id === page.value);
  const index = event.key === "Home" ? 0 : event.key === "End" ? pages.length - 1
    : (current + (event.key === "ArrowDown" ? 1 : -1) + pages.length) % pages.length;
  const next = pages[index].id;
  selectPage(next);
  dialog.value?.querySelector<HTMLButtonElement>(`#settings-tab-${next}`)?.focus();
}

defineExpose({ show });
</script>

<template>
  <dialog ref="dialog" class="modal" aria-labelledby="settings-title">
    <header class="settings-header">
      <h2 id="settings-title">设置</h2>
      <button class="close-dialog" aria-label="关闭设置" @click="dialog?.close()">×</button>
    </header>
    <div class="settings-content">
      <nav class="settings-nav" role="tablist" aria-label="设置分类" aria-orientation="vertical" @keydown="navigateTabs">
        <button v-for="item in pages" :key="item.id" :id="`settings-tab-${item.id}`" type="button"
          role="tab" :aria-controls="`settings-panel-${item.id}`" :aria-selected="page === item.id"
          :tabindex="page === item.id ? 0 : -1" @click="selectPage(item.id)">
          {{ item.label }}
        </button>
      </nav>
      <div class="settings-main">
        <section v-show="page === 'appearance'" id="settings-panel-appearance" role="tabpanel"
          aria-labelledby="settings-tab-appearance" class="settings-page">
          <h3>棋子外观</h3>
          <label class="setting">
            棋子字体
            <select v-model="settings.pieceFont" :disabled="loading || loadingFonts || !!fontError" @change="save">
              <option value="">{{ loadingFonts ? "正在读取字体…" : "默认（楷体）" }}</option>
              <option v-for="font in fonts" :key="font" :value="font">{{ font }}</option>
            </select>
          </label>
          <p v-if="fontError" class="development-note" role="alert">{{ fontError }}</p>
          <div class="font-preview" role="group" aria-label="棋子字体预览">
            <span v-for="piece in '帥仕相俥傌炮兵'" :key="piece" class="side-piece side-piece-red">{{ piece }}</span>
            <span v-for="piece in '將士象車馬砲卒'" :key="piece" class="side-piece side-piece-black">{{ piece }}</span>
          </div>
        </section>
        <section v-show="page === 'sound'" id="settings-panel-sound" role="tabpanel"
          aria-labelledby="settings-tab-sound" class="settings-page">
          <h3>音效</h3>
          <label class="setting">
            启用音效
            <input v-model="settings.soundEnabled" type="checkbox" role="switch" :disabled="loading" @change="save" />
          </label>
          <label class="setting" for="sound-volume">音量 <output>{{ settings.soundVolume }}</output></label>
          <input id="sound-volume" v-model.number="settings.soundVolume" type="range" min="0" max="100" :disabled="loading" @change="save(); playVolumePreview()" />
        </section>
        <section v-if="desktop" v-show="page === 'ai'" id="settings-panel-ai" role="tabpanel"
          aria-labelledby="settings-tab-ai" class="settings-page">
          <AiSettings v-if="aiVisited" />
        </section>
        <p v-if="error && page !== 'ai'" class="development-note" role="alert">{{ error }}</p>
      </div>
    </div>
  </dialog>
</template>

<style scoped>
.modal { width: min(640px, calc(100% - 36px)); padding: 0; max-height: calc(100svh - 48px); overflow: hidden; }
.settings-header { display: flex; align-items: center; justify-content: space-between; padding: 12px 15px 12px 24px; border-bottom: 1px solid #43523f; }
.settings-header h2 { margin: 0; font-size: 22px; line-height: 1.2; }
.close-dialog { position: static; line-height: 1; }
.settings-content { display: grid; grid-template-columns: 126px minmax(0, 1fr); height: min(410px, calc(100svh - 112px)); }
.settings-nav { display: flex; flex-direction: column; gap: 5px; padding: 16px 10px; border-right: 1px solid #43523f; background: #101e1766; }
.settings-nav button { text-align: left; padding: 11px 15px; border: 1px solid transparent; border-radius: 5px; color: #a9b59f; background: transparent; font-size: 14px; }
.settings-nav button[aria-selected="true"] { background: #cbb27c20; border-color: #b8a17155; color: #ead5ab; font-weight: 600; }
.settings-nav button:hover { color: #ead5ab; }
.settings-nav button:focus-visible { outline-offset: -3px; }
.settings-main { padding: 24px 26px; overflow-y: auto; min-width: 0; scrollbar-width: thin; }
.settings-page h3 { margin: 0 0 20px; color: #dfc99d; font-size: 15px; font-weight: 500; }
@media (max-width: 540px) {
  .settings-content { grid-template-columns: 88px minmax(0, 1fr); }
  .settings-nav { padding-inline: 7px; }
  .settings-nav button { padding-inline: 10px; }
  .settings-main { padding: 18px 14px; }
}
select { width: 66%; padding: 8px 10px; background: #101e17; color: inherit; border: 1px solid #657456; border-radius: 5px; font: inherit; }
.font-preview { display: grid; grid-template-columns: repeat(7, 1fr); justify-items: center; gap: 10px 0; }
.font-preview .side-piece { width: min(38px, 9vw); height: auto; aspect-ratio: 1; font-size: min(26px, 6vw); }
.setting { display: flex; align-items: center; justify-content: space-between; margin: 24px 0 10px; font-size: 14px; }
output { color: #dfc99d; font-variant-numeric: tabular-nums; }
input { cursor: pointer; margin: 0; }
input[type="range"] { width: 100%; accent-color: #d5b785; }
input[role="switch"] { appearance: none; width: 42px; height: 24px; padding: 3px; border-radius: 12px; background: #526152; }
input[role="switch"]::before { content: ""; display: block; width: 18px; height: 18px; border-radius: 50%; background: #e7eadd; }
input[role="switch"]:checked { background: #d5b785; }
input[role="switch"]:checked::before { transform: translateX(18px); background: #18271f; }
</style>
