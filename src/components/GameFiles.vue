<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { difficultyLevels, type GameOptions, type GameSnapshot, type LoadedGame } from "../types/game";

const props = defineProps<{ options: GameOptions; snapshot: GameSnapshot | null; selected: GameSnapshot | undefined; busy: boolean }>();
const emit = defineEmits<{ back: []; resume: [game: LoadedGame] }>();
const dialog = ref<HTMLDialogElement>();
const panel = ref<"confirm" | "name" | "resume" | "error">("name");
const pending = ref<"home" | "exit" | "branch" | null>(null);
const working = ref(false);
const message = ref("");
const saved = ref(false);
const title = ref(props.options.loaded?.name ?? "");
watch(() => props.snapshot, () => { saved.value = false; });
const linked = ref(props.options.loaded?.linked ?? false);
const input = ref("");
const side = ref(props.options.side);
const difficulty = ref(props.options.difficulty);
const ply = ref(0);
const review = computed(() => !!props.options.loaded?.review);
const unknown = computed(() => props.options.loaded?.unknown && ply.value === props.snapshot?.revision);
const canSaveAs = computed(() => !review.value && !!props.snapshot?.revision && !working.value);
const dirty = ref(false);
const canContinue = computed(() => props.selected?.result === "ongoing" && (review.value || props.selected.revision !== props.snapshot?.revision));
type Status = { dirty: boolean; name: string | null };

watch([() => props.snapshot, canSaveAs], async ([, enabled], _, onCleanup) => {
  dirty.value = false;
  if (!enabled) return;
  if (!linked.value) {
    dirty.value = true;
    return;
  }
  let current = true;
  onCleanup(() => { current = false; });
  try {
    const status = await invoke<Status>("game_status");
    if (current) dirty.value = status.dirty;
  } catch (cause) {
    if (current) fail(cause);
  }
}, { immediate: true });

function show(page: typeof panel.value) {
  panel.value = page;
  void nextTick(() => {
    if (!dialog.value?.open) dialog.value?.showModal();
    if (!working.value) focusDefault();
  });
}

function focusDefault() {
  const target = dialog.value?.querySelector<HTMLElement>("[autofocus]");
  target?.focus();
  if (target instanceof HTMLInputElement) target.select();
}

watch(working, busy => {
  if (!busy && dialog.value?.open) focusDefault();
}, { flush: "post" });

function fail(cause: unknown) {
  message.value = String(cause);
  show("error");
}

async function leave(action: NonNullable<typeof pending.value>) {
  if (working.value || dialog.value?.open) return;
  pending.value = action;
  if (action === "branch") ply.value = props.selected!.revision;
  working.value = true;
  try {
    if ((await invoke<Status>("game_status")).dirty) show("confirm");
    else await proceed();
  } catch (cause) { fail(cause); }
  finally { working.value = false; }
}

async function proceed() {
  try {
    if (pending.value === "branch") {
      side.value = props.options.side;
      difficulty.value = props.options.difficulty;
      show("resume");
    } else if (pending.value === "exit") await getCurrentWindow().destroy();
    else if (pending.value === "home") emit("back");
    else dialog.value?.close();
  } catch (cause) { fail(cause); }
}

function save(asNew: boolean, leaving = false) {
  if (!leaving) pending.value = null;
  if (asNew || !linked.value) {
    const now = new Date();
    const stamp = now.toLocaleDateString("sv-SE") + " " + now.toTimeString().slice(0, 5).replace(":", "-");
    input.value = title.value || stamp + " " + props.options.difficulty + (props.options.side === "red" ? " 执红" : " 执黑");
    show("name");
  } else void write();
}

async function write(name?: string) {
  if (working.value || !props.snapshot) return;
  working.value = true;
  try {
    const status = await invoke<Status>("game_save", { gameId: props.snapshot.game_id, name });
    title.value = status.name!;
    linked.value = true;
    saved.value = true;
    if (pending.value && (await invoke<Status>("game_status")).dirty) show("confirm");
    else await proceed();
  } catch (cause) { fail(cause); }
  finally { working.value = false; }
}

async function resume() {
  working.value = true;
  try {
    const game = await invoke<LoadedGame>("game_continue_from", {
      gameId: props.snapshot!.game_id, ply: ply.value, side: side.value, difficulty: difficulty.value,
    });
    dialog.value?.close();
    emit("resume", game);
  } catch (cause) { fail(cause); }
  finally { working.value = false; }
}
defineExpose({ leave });
</script>

<template>
  <span class="file-title" role="status" :title="title">{{ title || '（未保存）' }}{{ review ? ' · 复盘' : saved ? ' · 已保存' : '' }}</span>
  <button class="file-action return-home" @click="leave('home')">退出对弈</button>
  <template v-if="!review">
    <button class="file-action" :disabled="!canSaveAs || !dirty" @click="save(false)">保存</button>
    <button class="file-action" :disabled="!canSaveAs" @click="save(true)">另存为</button>
  </template>
  <button v-if="canContinue" class="file-action" :disabled="busy || working" @click="leave('branch')">从此处续弈</button>
  <dialog ref="dialog" class="modal" aria-labelledby="file-heading" @cancel="working && $event.preventDefault()">
    <template v-if="panel === 'confirm'">
      <h2 id="file-heading">保存当前棋局？</h2>
      <p class="modal-description">当前棋局有尚未保存的修改。</p>
      <div class="exit-actions">
        <button class="modal-primary" :disabled="working" autofocus @click="save(false, true)">保存</button>
        <button class="modal-secondary" :disabled="working" @click="proceed">不保存</button>
        <button class="modal-secondary" :disabled="working" @click="dialog?.close()">取消</button>
      </div>
    </template>
    <form v-else-if="panel === 'name'" @submit.prevent="write(input.trim())">
      <h2 id="file-heading">保存棋局</h2>
      <label>棋局名称<input v-model="input" class="save-input" autofocus required maxlength="120" /></label>
      <p class="modal-description">同名棋谱会自动追加序号。</p>
      <div class="exit-actions">
        <button class="modal-primary" :disabled="working || !input.trim()">保存</button>
        <button type="button" class="modal-secondary" :disabled="working" @click="dialog?.close()">取消</button>
      </div>
    </form>
    <form v-else-if="panel === 'resume'" @submit.prevent="resume">
      <h2 id="file-heading">{{ unknown ? '请选择新的难度' : '从此处续弈' }}</h2>
      <p class="modal-description">第 {{ ply }} 步 · {{ unknown ? '原难度无法识别' : '续弈将创建独立棋局' }}</p>
      <fieldset v-if="!unknown"><legend>执棋方</legend>
        <div class="choices">
          <label :class="{ selected: side === 'red' }"><input v-model="side" type="radio" value="red" />执红</label>
          <label :class="{ selected: side === 'black' }"><input v-model="side" type="radio" value="black" />执黑</label>
        </div>
      </fieldset>
      <fieldset><legend>电脑难度</legend>
        <div class="choices"><label v-for="level in difficultyLevels" :key="level" :class="{ selected: difficulty === level }"><input v-model="difficulty" type="radio" :value="level" />{{ level }}</label></div>
      </fieldset>
      <div class="exit-actions">
        <button class="modal-primary" :disabled="working" autofocus>开始续弈</button>
        <button class="modal-secondary" type="button" :disabled="working" @click="dialog?.close()">取消</button>
      </div>
    </form>
    <template v-else>
      <h2 id="file-heading">操作未完成</h2>
      <p class="modal-description" role="alert">{{ message }}</p>
      <button class="modal-primary" autofocus @click="dialog?.close()">返回棋局</button>
    </template>
  </dialog>
</template>

<style scoped>
.file-title { margin-right: auto; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #b4bea7; font-size: 12px; line-height: 22px; }
.file-action { flex: none; color: #dfc99d; background: transparent; border: 1px solid #b8a17155; border-radius: 3px; padding: 3px 9px; font-size: 12px; line-height: 14px; }
.file-action:disabled { opacity: .45; cursor: default; }
.file-action:hover:enabled { background: #d7bd8914; }
.return-home { margin-right: 12px; border-color: #b8a17133; color: #a3ab98; }
.return-home:hover { color: #c5ccb9; border-color: #b8a17166; }
.save-input { margin-top: 10px; }
</style>
