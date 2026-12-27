<script setup lang="ts">
import { onUnmounted, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import WindowTitleBar from "./components/WindowTitleBar.vue";
import SettingsDialog from "./components/SettingsDialog.vue";
import ExitDialog from "./components/ExitDialog.vue";
import HomeView from "./views/HomeView.vue";
import PracticeView from "./views/PracticeView.vue";
import ManualLibraryView from "./views/ManualLibraryView.vue";
import GameView from "./views/GameView.vue";
import type { GameOptions } from "./types/game";

defineProps<{ debug: boolean }>();
const practice = ref(false);
const manuals = ref(false);
const game = ref<GameOptions | null>(null);
const gameView = ref<InstanceType<typeof GameView>>();
const settingsDialog = ref<InstanceType<typeof SettingsDialog>>();
const exitDialog = ref<InstanceType<typeof ExitDialog>>();
const exiting = ref(false);
const exitError = ref("");

async function requestExit() {
  if (gameView.value) return gameView.value.exit();
  if (practice.value || manuals.value || !isTauri()) {
    exitDialog.value?.show();
    return;
  }
  if (exiting.value) return;
  exiting.value = true;
  exitError.value = "";
  try {
    await getCurrentWindow().destroy();
  } catch {
    exitError.value = "暂时无法退出，请稍后重试。";
    exiting.value = false;
  }
}

if (isTauri()) {
  const listener = listen("app-close-requested", requestExit);
  onUnmounted(() => { void listener.then(unlisten => unlisten()); });
}
</script>

<template>
  <WindowTitleBar :debug="debug" @request-close="requestExit" @request-settings="settingsDialog?.show()" />
  <p v-if="exitError" class="exit-error" role="alert">{{ exitError }}</p>
  <GameView v-if="game" ref="gameView" :options="game" @back="game = null" />
  <PracticeView v-else-if="practice" @back="practice = false" />
  <ManualLibraryView v-else-if="manuals" @back="manuals = false" />
  <HomeView v-else @practice="practice = true" @manuals="manuals = true" @start-game="game = $event" @request-exit="requestExit" @request-settings="settingsDialog?.show()" />
  <SettingsDialog ref="settingsDialog" />
  <ExitDialog ref="exitDialog" />
</template>

<style scoped>
.exit-error { position: fixed; top: var(--titlebar-height); right: 24px; z-index: 60; color: #e8aa92; font-size: 13px; }
</style>
