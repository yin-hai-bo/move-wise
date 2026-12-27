<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { renderAiMarkdown } from "../chess/aiMarkdown";
const props = defineProps<{ evidence: object; identity: string; disabled: boolean }>();
const busy = ref(false);
const explanation = ref("");
const formatted = computed(() => renderAiMarkdown(explanation.value));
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
    <button :disabled="busy || disabled" @click="explain">{{ busy ? "AI正在思考……" : explanation ? "重新讲解" : "AI 讲解" }}</button>
    <p v-if="error" role="alert">{{ error }}</p>
    <div v-if="explanation" class="answer" role="region" aria-label="AI 讲解结果" v-html="formatted" />
  </section>
</template>
<style scoped>
.ai-explanation { margin: 14px 0; }
button { width: 100%; border: 1px solid #b8a17166; border-radius: 4px; padding: 9px; color: #dfc99d; background: transparent; font-size: 12px; }
button:disabled { opacity: .5; }
.answer { overflow-wrap: anywhere; font-size: 13px; line-height: 1.75; color: #d4d9c9; margin-top: 12px; user-select: text; }
.answer :deep(*) { user-select: text; }
.answer :deep(> :first-child) { margin-top: 0; }
.answer :deep(> :last-child) { margin-bottom: 0; }
.answer :deep(p) { margin: 0 0 10px; }
.answer :deep(h1), .answer :deep(h2), .answer :deep(h3), .answer :deep(h4), .answer :deep(h5), .answer :deep(h6) { color: #ead5ab; font-size: 14px; line-height: 1.5; margin: 12px 0 7px; }
.answer :deep(strong) { color: #ead5ab; }
.answer :deep(ul), .answer :deep(ol) { padding-left: 19px; margin: 6px 0 10px; }
.answer :deep(li + li) { margin-top: 4px; }
.answer :deep(blockquote) { margin: 8px 0; padding-left: 10px; border-left: 2px solid #b8a17166; color: #b4bea7; }
.answer :deep(code) { font: 12px Consolas, monospace; background: #101e17; border-radius: 3px; padding: 1px 4px; }
.answer :deep(pre) { white-space: pre-wrap; margin: 8px 0; padding: 8px; background: #101e17; border-radius: 4px; }
.answer :deep(pre code) { padding: 0; }
.answer :deep(table) { border-collapse: collapse; margin: 8px 0; font-size: 12px; }
.answer :deep(th), .answer :deep(td) { border: 1px solid #b8a17144; padding: 4px 6px; }
p { font-size: 12px; color: #e09483; }
</style>
