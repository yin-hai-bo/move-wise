<script setup lang="ts">
import { ref } from "vue";
import WindowTitleBar from "./components/WindowTitleBar.vue";
import ExitDialog from "./components/ExitDialog.vue";
import HomeView from "./views/HomeView.vue";
import GameView from "./views/GameView.vue";
import type { GameOptions } from "./types/game";

const game = ref<GameOptions | null>(null);
const exitDialog = ref<InstanceType<typeof ExitDialog>>();
</script>

<template>
  <WindowTitleBar @request-close="exitDialog?.show()" />
  <GameView v-if="game" :options="game" @back="game = null" />
  <HomeView v-else @start-game="game = $event" @request-exit="exitDialog?.show()" />
  <ExitDialog ref="exitDialog" />
</template>
