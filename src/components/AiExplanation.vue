<script setup lang="ts">
import { ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
const props = defineProps<{ evidence: object; identity: string; disabled: boolean }>();
const busy = ref(false);
const explanation = ref("");
const error = ref("");
let request = 0;
watch(() => props.identity, () => { request++; explanation.value = ""; error.value = ""; busy.value = false; });

async function explain() {
  if (busy.value || props.disabled) return;
  const id = ++request;
  busy.value = true;
  error.value = "";
  explanation.value = "";
  try {
    const result = await invoke<string>("ai_explain", { evidence: props.evidence });
    if (id === request) explanation.value = result;
  } catch (cause) {
    if (id === request) error.value = String(cause);
  } finally {
    if (id === request) busy.value = false;
  }
}
</script>
<template>
  <section class="ai-explanation">
    <button :disabled="busy || disabled" @click="explain">{{ busy ? "AI 正在讲解…" : explanation ? "重新讲解" : "AI 讲解" }}</button>
    <p v-if="error" role="alert">{{ error }}</p>
    <div v-if="explanation" class="answer" role="status">{{ explanation }}</div>
  </section>
</template>
<style scoped>
.ai-explanation { margin: 14px 0; }
button { width: 100%; border: 1px solid #b8a17166; border-radius: 4px; padding: 9px; color: #dfc99d; background: transparent; font-size: 12px; }
button:disabled { opacity: .5; }
.answer { white-space: pre-wrap; overflow-wrap: anywhere; font-size: 13px; line-height: 1.8; color: #d4d9c9; margin-top: 9px; user-select: text; }
p { font-size: 12px; color: #e09483; }
</style>
