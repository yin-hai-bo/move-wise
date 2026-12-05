import { createApp } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import App from "./App.vue";
import { installWindowPolicy } from "./windowPolicy";
import "./styles.css";

async function bootstrap() {
  const debug = isTauri()
    ? await invoke<boolean>("is_debug_build").catch(() => false)
    : import.meta.env.DEV;
  installWindowPolicy(debug);
  createApp(App).mount("#app");
}

void bootstrap();
