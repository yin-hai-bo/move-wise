import { ref } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type { SoundSettings } from "./audio/feedback";
import type { Difficulty, Side } from "./types/game";

type Settings = SoundSettings & { pieceFont: string; playerSide: Side; difficulty: Difficulty };
export const settings = ref<Settings>({
  soundEnabled: true, soundVolume: 100, pieceFont: "", playerSide: "red", difficulty: "入门",
});
export const loading = ref(isTauri());
export const settingsError = ref("");
export const settingsReady = loading.value
  ? invoke<Settings>("load_settings")
    .then(value => { settings.value = value; })
    .catch(() => { settingsError.value = "无法读取设置，已使用默认值。"; })
    .finally(() => { loading.value = false; })
  : Promise.resolve();

let writes = Promise.resolve();
export function saveSettings() {
  if (!isTauri()) return;
  const value = { ...settings.value };
  writes = writes.then(async () => {
    try {
      await invoke("save_settings", { settings: value });
      settingsError.value = "";
    } catch {
      settingsError.value = "设置未能保存，本次运行仍会生效。";
    }
  });
}
