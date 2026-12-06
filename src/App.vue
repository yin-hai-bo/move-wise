<script setup lang="ts">
import { ref } from "vue";
import WindowTitleBar from "./components/WindowTitleBar.vue";
import ExitDialog from "./components/ExitDialog.vue";
import HomeView from "./views/HomeView.vue";
import GameView from "./views/GameView.vue";
import type { GameOptions } from "./types/game";

const coachPreview = ref(import.meta.env.DEV && new URLSearchParams(window.location.search).get("preview") === "coach");
const game = ref<GameOptions | null>(coachPreview.value ? { side: "red", difficulty: "入门" } : null);
const exitDialog = ref<InstanceType<typeof ExitDialog>>();
</script>

<template>
  <WindowTitleBar @request-close="exitDialog?.show()" />
  <GameView v-if="game" :options="game" :prototype="coachPreview" @back="game = null; coachPreview = false" />
  <HomeView v-else @start-game="game = $event" @request-exit="exitDialog?.show()" />
  <ExitDialog ref="exitDialog" />
</template>
