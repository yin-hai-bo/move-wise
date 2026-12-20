<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { GameOptions, GameSnapshot, LoadedGame } from "../types/game";
import ChessBoard from "./ChessBoard.vue";

type Entry = { file: string; name: string; modified: number; plies: number; detail: string };
const emit = defineEmits<{ load: [game: GameOptions] }>();
const library = ref<{ directory: string; files: Entry[] }>({ directory: "", files: [] });
const query = ref("");
const error = ref("");
const busy = ref(false);
const confirmDelete = ref<HTMLDialogElement>();
const pending = ref<Entry>();
const preview = ref<GameSnapshot | null>();

watch(pending, async (item, _, onCleanup) => {
  preview.value = undefined;
  if (!item) return;
  let current = true;
  onCleanup(() => { current = false; });
  try {
    const position = await invoke<GameSnapshot>("game_preview_save", { file: item.file, modified: item.modified });
    if (current) preview.value = position;
  } catch {
    if (current) preview.value = null;
  }
});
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

function askDelete(item: Entry) {
  pending.value = item;
  confirmDelete.value?.showModal();
}

async function deleteSave() {
  if (!pending.value || busy.value) return;
  const { file, modified } = pending.value;
  busy.value = true;
  error.value = "";
  try {
    await invoke("game_delete_save", { folder: library.value.directory, file, modified });
    await refresh();
  } catch (cause) {
    error.value = String(cause);
  } finally {
    busy.value = false;
    confirmDelete.value?.close();
  }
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
    <div v-for="item in files" :key="item.file" class="record">
      <button class="open-save" :disabled="busy" :title="item.file" @click="load(item.file)">
        <b>{{ item.name }}</b>
        <small>{{ item.detail }} {{ item.plies ? '· ' + Math.ceil(item.plies / 2) + ' 回合' : '' }}</small>
        <small>{{ new Date(item.modified).toLocaleString() }}</small>
      </button>
      <button class="delete-save" :disabled="busy" title="删除存档" :aria-label="'删除存档 ' + item.name" @click="askDelete(item)">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7" />
        </svg>
      </button>
    </div>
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
  <dialog ref="confirmDelete" class="modal" aria-labelledby="delete-title" @cancel="busy && $event.preventDefault()" @close="pending = undefined">
    <h2 id="delete-title">删除存档？</h2>
    <p class="modal-description">将「{{ pending?.name }}」移入系统回收站？</p>
    <small>{{ pending?.file }}</small>
    <div class="save-preview" aria-live="polite">
      <ChessBoard v-if="preview" :side="preview.player_side" :fen="preview.fen" :last-move="preview.moves[preview.moves.length - 1]"
        :selected="null" :legal-moves="[]" :interactive="false" />
      <small v-else>{{ preview === null ? '无法预览该棋谱的最后局面' : '正在读取最后局面…' }}</small>
    </div>
    <div class="exit-actions">
      <button class="modal-secondary" :disabled="busy" autofocus @click="confirmDelete?.close()">取消</button>
      <button class="modal-primary" :disabled="busy || preview === undefined" @click="deleteSave">移入回收站</button>
    </div>
  </dialog>
</template>

<style scoped>
.records { max-height: 32vh; overflow: auto; margin: 12px 0; }
.records button, details button { background: transparent; border: 0; color: #dfc99d; padding: 10px 12px; }
.record { display: flex; align-items: center; border-bottom: 1px solid #43523f; }
.open-save { flex: 1; min-width: 0; display: grid; text-align: left; gap: 6px; overflow-wrap: anywhere; }
.records .delete-save { display: grid; place-items: center; color: #aebba6; border-radius: 5px; }
.records .delete-save:hover, .records .delete-save:focus-visible { color: #f09b86; background: #b4453226; }
dialog { overflow-wrap: anywhere; }
.save-preview { display: grid; place-items: center; width: min(100%, 42vh, 320px); aspect-ratio: 9 / 10; margin: 16px auto 0; }
.records button:hover, details button:hover { background: #d5b78514; }
small, details { color: #aebba6; font-size: 12px; }
details { margin: 18px 0; overflow-wrap: anywhere; }
summary { cursor: pointer; }
</style>
