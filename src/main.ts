import { createApp } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.vue";
import MoveHistoryView from "./views/MoveHistoryView.vue";
import { moveHistoryWindow } from "./moveHistory";
import { installWindowPolicy } from "./windowPolicy";
import "./styles.css";

async function bootstrap() {
  const debug = isTauri()
    ? await invoke<boolean>("is_debug_build").catch(() => false)
    : import.meta.env.DEV;
  installWindowPolicy(debug);
  const isMoveHistory = isTauri() && getCurrentWindow().label === moveHistoryWindow;
  createApp(isMoveHistory ? MoveHistoryView : App).mount("#app");
}

void bootstrap();
