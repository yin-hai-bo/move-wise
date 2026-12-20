import { createApp } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.vue";
import LinePreviewView from "./views/LinePreviewView.vue";
import MoveHistoryView from "./views/MoveHistoryView.vue";
import { linePreviewWindow } from "./linePreview";
import { moveHistoryWindow } from "./moveHistory";
import { installWindowPolicy } from "./windowPolicy";
import "./styles.css";

async function bootstrap() {
  const debug = isTauri()
    ? await invoke<boolean>("is_debug_build").catch(() => false)
    : import.meta.env.DEV;
  installWindowPolicy(debug);
  const label = isTauri() ? getCurrentWindow().label : "main";
  const view = label === linePreviewWindow ? LinePreviewView : label === moveHistoryWindow ? MoveHistoryView : App;
  createApp(view, view === App ? { debug } : null).mount("#app");
}

void bootstrap();
