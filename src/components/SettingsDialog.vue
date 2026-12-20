<script setup lang="ts">
import { ref, watchSyncEffect } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { applySoundSettings, playVolumePreview, type SoundSettings } from "../audio/feedback";

const dialog = ref<HTMLDialogElement>();
const settings = ref<SoundSettings>({ soundEnabled: true, soundVolume: 100 });
const loading = ref(isTauri());
const error = ref("");

if (loading.value) {
  invoke<SoundSettings>("load_settings")
    .then(value => { settings.value = value; })
    .catch(() => { error.value = "无法读取设置，已使用默认值。"; })
    .finally(() => { loading.value = false; });
}

watchSyncEffect(() => applySoundSettings(loading.value ? { soundEnabled: false, soundVolume: 0 } : settings.value));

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

defineExpose({ show: () => dialog.value?.showModal() });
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
    <p v-if="error" class="development-note" role="alert">{{ error }}</p>
  </dialog>
</template>

<style scoped>
.modal { padding: 0 24px 28px; }
.settings-header { display: flex; align-items: center; justify-content: space-between; margin: 0 -24px; padding: 12px 15px 12px 24px; border-bottom: 1px solid #43523f; }
.settings-header h2 { margin: 0; font-size: 22px; line-height: 1.2; }
.close-dialog { position: static; line-height: 1; }
.setting { display: flex; align-items: center; justify-content: space-between; margin: 24px 0 10px; font-size: 14px; }
output { color: #dfc99d; font-variant-numeric: tabular-nums; }
input { cursor: pointer; margin: 0; }
input[type="range"] { width: 100%; accent-color: #d5b785; }
input[role="switch"] { appearance: none; width: 42px; height: 24px; padding: 3px; border-radius: 12px; background: #526152; }
input[role="switch"]::before { content: ""; display: block; width: 18px; height: 18px; border-radius: 50%; background: #e7eadd; }
input[role="switch"]:checked { background: #d5b785; }
input[role="switch"]:checked::before { transform: translateX(18px); background: #18271f; }
</style>
