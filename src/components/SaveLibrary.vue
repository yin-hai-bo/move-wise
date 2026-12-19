<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { GameOptions, LoadedGame } from "../types/game";

type Entry = { file: string; name: string; modified: number; plies: number; detail: string };
const emit = defineEmits<{ load: [game: GameOptions] }>();
const library = ref<{ directory: string; files: Entry[] }>({ directory: "", files: [] });
const query = ref("");
const error = ref("");
const busy = ref(false);
const files = computed(() => library.value.files.filter(item => item.name.includes(query.value.trim())));

async function refresh(reset?: boolean) {
  busy.value = true;
  error.value = "";
  try {
    if (reset !== undefined) await invoke("select_directory", { reset });
    library.value = await invoke("game_list_saves");
  } catch (cause) {
    library.value = { directory: "", files: [] };
    error.value = String(cause);
  } finally { busy.value = false; }
}

async function load(file?: string) {
  busy.value = true;
  error.value = "";
  try {
    const loaded = await invoke<LoadedGame | null>("game_load", { file });
    if (loaded) emit("load", { loaded, side: loaded.history[0].player_side, difficulty: loaded.difficulty ?? "入门" });
  } catch (cause) { error.value = String(cause); }
  finally { busy.value = false; }
}
onMounted(() => refresh());
defineExpose({ busy });
</script>

<template>
  <p class="eyebrow">CONTINUE YOUR JOURNEY</p>
  <h2 id="panel-title">回到你的棋局</h2>
  <input v-model="query" class="save-input" type="search" aria-label="搜索棋局名称" placeholder="搜索棋局名称" />
  <div class="records" :aria-busy="busy">
    <button v-for="item in files" :key="item.file" :disabled="busy" :title="item.file" @click="load(item.file)">
      <b>{{ item.name }}</b>
      <small>{{ item.detail }} {{ item.plies ? '· ' + Math.ceil(item.plies / 2) + ' 回合' : '' }}</small>
      <small>{{ new Date(item.modified).toLocaleString() }}</small>
    </button>
    <p v-if="!files.length" class="modal-description">{{ busy ? '正在读取…' : query ? '没有匹配的棋局' : '当前目录暂无棋谱' }}</p>
  </div>
  <details>
    <summary>存盘目录设置</summary>
    <p>{{ library.directory }}</p>
    <button :disabled="busy" @click="refresh(false)">更改目录</button>
    <button :disabled="busy" @click="refresh(true)">恢复默认</button>
    <p>更改目录不会移动已有棋谱。</p>
  </details>
  <p v-if="error" role="alert" class="development-note">{{ error }}</p>
  <button class="modal-secondary" :disabled="busy" @click="load()">打开其他文件…</button>
</template>

<style scoped>
.records { max-height: 32vh; overflow: auto; margin: 12px 0; }
.records button, details button { background: transparent; border: 0; color: #dfc99d; padding: 10px 12px; }
.records button { width: 100%; display: grid; text-align: left; gap: 6px; border-bottom: 1px solid #43523f; overflow-wrap: anywhere; }
.records button:hover, details button:hover { background: #d5b78514; }
small, details { color: #aebba6; font-size: 12px; }
details { margin: 18px 0; overflow-wrap: anywhere; }
summary { cursor: pointer; }
</style>
