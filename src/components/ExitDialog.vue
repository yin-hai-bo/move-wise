<script setup lang="ts">
import { ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";


const dialog = ref<HTMLDialogElement>();
const error = ref("");
const busy = ref(false);

function show() {
  if (dialog.value?.open) return;
  error.value = "";
  dialog.value?.showModal();
}

async function exitApp() {
  if (busy.value) return;
  if (!isTauri()) {
    error.value = "当前为网页预览，请关闭浏览器标签页退出。";
    return;
  }
  busy.value = true;
  error.value = "";
  try {
    await getCurrentWindow().destroy();
  } catch {
    error.value = "暂时无法退出，请稍后重试。";
    busy.value = false;
  }
}

defineExpose({ show });
</script>

<template>
  <dialog ref="dialog" class="modal" aria-labelledby="exit-title"
    @click="!busy && $event.target === dialog && dialog?.close()" @cancel="busy && $event.preventDefault()">
    <button class="close-dialog" aria-label="关闭弹窗" :disabled="busy" @click="dialog?.close()">×</button>
    <p class="eyebrow">UNTIL THE NEXT MOVE</p>
    <h2 id="exit-title">暂别棋盘？</h2>
    <p class="modal-description">休息一下，下次再续新的思考。</p>
    <p v-if="error" role="alert" class="development-note">{{ error }}</p>
    <div class="exit-actions">
      <button class="modal-primary" :disabled="busy" autofocus @click="dialog?.close()">再留一会</button>
      <button class="modal-secondary" :disabled="busy" @click="exitApp()">退出弈知</button>
    </div>
  </dialog>
</template>
