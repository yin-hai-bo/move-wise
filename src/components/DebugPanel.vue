<script setup lang="ts">
import { onMounted, ref } from "vue";
import { START_FEN, type FinishReason } from "../chess/board";
import ChessBoard from "./ChessBoard.vue";
import FinishEffect from "./FinishEffect.vue";

defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement>();
const effect = ref<FinishReason | null>(null);
const replay = ref(0);

function preview(reason: FinishReason) {
  effect.value = reason;
  replay.value++;
}

onMounted(() => dialog.value?.showModal());
</script>

<template>
  <dialog ref="dialog" class="modal debug-panel" aria-labelledby="debug-title" @close="$emit('close')">
    <button class="close-dialog" aria-label="关闭开发调试" @click="dialog?.close()">×</button>
    <h2 id="debug-title">开发调试</h2>
    <ChessBoard :fen="START_FEN" side="red" :selected="null" :legal-moves="[]" :interactive="false">
      <FinishEffect v-if="effect" :key="replay" :reason="effect" @done="effect = null" />
    </ChessBoard>
    <div class="preview-actions">
      <button class="modal-secondary" autofocus :aria-pressed="effect === 'checkmate'" @click="preview('checkmate')">查看绝杀特效</button>
      <button class="modal-secondary" :aria-pressed="effect === 'stalemate'" @click="preview('stalemate')">查看困毙特效</button>
    </div>
  </dialog>
</template>

<style scoped>
.debug-panel { width: min(560px, 94vw); padding: 24px 30px; }
.playing-board { width: min(100%, 68vh - 66px); margin: auto; overflow: hidden; }
.preview-actions { display: flex; gap: 12px; margin-top: 18px; }
.preview-actions button { flex: 1; }
.preview-actions button[aria-pressed="true"] { background: #d5b785; color: #18271f; }
</style>
