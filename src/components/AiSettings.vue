<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

type Config = { baseUrl: string; model: string; hasKey: boolean };
const config = ref<Config>({ baseUrl: "", model: "", hasKey: false });
const savedBaseUrl = ref("");
const savedKey = computed(() => config.value.hasKey && config.value.baseUrl === savedBaseUrl.value);
const apiKey = ref("");
const busy = ref(true);
const message = ref("");
const failed = ref(false);

onMounted(async () => {
  try {
    config.value = await invoke<Config>("ai_config");
    savedBaseUrl.value = config.value.baseUrl;
  }
  catch (error) { failed.value = true; message.value = String(error); }
  finally { busy.value = false; }
});

async function save(test = false, clear = false) {
  busy.value = true;
  failed.value = false;
  message.value = "";
  try {
    const draft = {
      baseUrl: config.value.baseUrl, model: config.value.model,
      apiKey: clear ? "" : apiKey.value || null,
    };
    if (test) {
      await invoke("ai_test", draft);
    } else {
      config.value = await invoke<Config>("ai_save_config", draft);
      savedBaseUrl.value = config.value.baseUrl;
      apiKey.value = "";
    }
    message.value = test ? "连接成功。" : "AI 配置已保存。";
  } catch (error) {
    failed.value = true;
    message.value = String(error);
  } finally { busy.value = false; }
}
</script>

<template>
  <form class="ai-settings" aria-labelledby="ai-title" @submit.prevent="!busy && save()">
    <h3 id="ai-title">模型服务配置</h3>
    <p class="api-format">使用 OpenAI 兼容 API 格式（Chat Completions）。</p>
    <label>API Base URL<input v-model.trim="config.baseUrl" maxlength="1024" placeholder="https://api.example.com/v1" :disabled="busy" /></label>
    <label>Model<input v-model.trim="config.model" maxlength="256" placeholder="模型名称" :disabled="busy" /></label>
    <label>API Key<input v-model="apiKey" type="password" maxlength="256" autocomplete="off"
      :class="{ 'saved-key': savedKey }" :placeholder="savedKey ? '********' : '输入 API Key'" :disabled="busy" /></label>
    <p>点击 AI 讲解时，棋局与引擎分析会发送给配置的服务商。测试连接和讲解可能产生 API 费用。</p>
    <div class="actions">
      <button type="submit" class="save-config" :disabled="busy">保存</button>
      <button type="button" :disabled="busy || !config.baseUrl || !config.model" @click="save(true)">测试</button>
      <button v-if="config.hasKey" type="button" :disabled="busy" @click="save(false, true)">清除 Key</button>
    </div>
    <p v-if="message" :role="failed ? 'alert' : 'status'">{{ message }}</p>
  </form>
</template>

<style scoped>

h3 { margin: 0 0 12px; color: #dfc99d; font-size: 15px; font-weight: 500; }
.api-format { margin: 0 0 16px; }
label { display: grid; gap: 5px; margin: 12px 0; font-size: 12px; }
input { width: 100%; border: 1px solid #657456; background: #101e17; color: inherit; border-radius: 4px; padding: 8px; font: inherit; font-family: Consolas, "Cascadia Mono", monospace; user-select: text; }
label:has(input:focus-visible) { outline: none; }
input:focus { outline: none; border-color: #e5c38a; }
.saved-key::placeholder { color: inherit; opacity: 1; }
p { font-size: 12px; line-height: 1.6; color: #a9b59f; }
.actions { display: flex; justify-content: flex-end; gap: 8px; flex-wrap: wrap; max-width: none; }
button { border: 1px solid #b8a17166; border-radius: 4px; padding: 7px 10px; color: #dfc99d; background: transparent; font-size: 12px; }
.save-config { border-color: #c9ae7c; background: #d5b785; color: #1a271e; }
button:disabled { opacity: .5; }
[role="alert"] { color: #e09483; }
</style>
