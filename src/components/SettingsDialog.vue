<script setup lang="ts">
import { ref, watchSyncEffect } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { applySoundSettings, playVolumePreview, type SoundSettings } from "../audio/feedback";

type Settings = SoundSettings & { pieceFont: string };
const dialog = ref<HTMLDialogElement>();
const settings = ref<Settings>({ soundEnabled: true, soundVolume: 100, pieceFont: "" });
const fonts = ref<string[]>();
const loadingFonts = ref(false);
const fontError = ref("");
const loading = ref(isTauri());
const error = ref("");

if (loading.value) {
  invoke<Settings>("load_settings")
    .then(value => { settings.value = value; })
    .catch(() => { error.value = "无法读取设置，已使用默认值。"; })
    .finally(() => { loading.value = false; });
}

watchSyncEffect(() => applySoundSettings(loading.value ? { soundEnabled: false, soundVolume: 0 } : settings.value));
watchSyncEffect(() => {
  const font = settings.value.pieceFont;
  document.documentElement.style.setProperty("--piece-font", font ? `"${CSS.escape(font)}", var(--default-piece-font)` : "");
});

let writes = Promise.resolve();
function save() {
  if (!isTauri()) return;
  const value = { ...settings.value };
  writes = writes.then(async () => {
    try {
      await invoke("save_settings", { settings: value });
      error.value = "";
    } catch {
      error.value = "设置未能保存，本次运行仍会生效。";
    }
  });
}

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

defineExpose({ show });
</script>

<template>
  <dialog ref="dialog" class="modal" aria-labelledby="settings-title">
    <header class="settings-header">
      <h2 id="settings-title">设置</h2>
      <button class="close-dialog" aria-label="关闭设置" @click="dialog?.close()">×</button>
    </header>
    <label class="setting">
      音效
      <input v-model="settings.soundEnabled" type="checkbox" role="switch" :disabled="loading" @change="save" />
    </label>
    <label class="setting" for="sound-volume">音量 <output>{{ settings.soundVolume }}</output></label>
    <input id="sound-volume" v-model.number="settings.soundVolume" type="range" min="0" max="100" :disabled="loading" @change="save(); playVolumePreview()" />
    <section class="appearance" aria-labelledby="appearance-title">
      <h3 id="appearance-title">棋子外观</h3>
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
    <p v-if="error" class="development-note" role="alert">{{ error }}</p>
  </dialog>
</template>

<style scoped>
.modal { padding: 0 24px 28px; }
.settings-header { display: flex; align-items: center; justify-content: space-between; margin: 0 -24px; padding: 12px 15px 12px 24px; border-bottom: 1px solid #43523f; }
.settings-header h2 { margin: 0; font-size: 22px; line-height: 1.2; }
.close-dialog { position: static; line-height: 1; }
.appearance { margin-top: 20px; border-top: 1px solid #43523f; }
.appearance h3 { color: #dfc99d; font-size: 15px; font-weight: 500; margin: 20px 0 0; }
.appearance .setting { margin: 14px 0 20px; }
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
