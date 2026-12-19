<script setup lang="ts">
import { onUnmounted, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import WindowTitleBar from "./components/WindowTitleBar.vue";
import ExitDialog from "./components/ExitDialog.vue";
import HomeView from "./views/HomeView.vue";
import GameView from "./views/GameView.vue";
import type { GameOptions } from "./types/game";

const game = ref<GameOptions | null>(null);
const gameView = ref<InstanceType<typeof GameView>>();
const exitDialog = ref<InstanceType<typeof ExitDialog>>();

function requestExit() {
  gameView.value?.cancelLinePreview();
  exitDialog.value?.show();
}

if (isTauri()) {
  const listener = listen("app-close-requested", requestExit);
  onUnmounted(() => { void listener.then(unlisten => unlisten()); });
}
</script>

<template>
  <WindowTitleBar @request-close="requestExit" />
  <GameView v-if="game" ref="gameView" :options="game" @back="game = null" />
  <HomeView v-else @start-game="game = $event" @request-exit="requestExit" />
  <ExitDialog ref="exitDialog" :has-moves="gameView?.hasMoves ?? false" />
</template>
