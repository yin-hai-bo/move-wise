export function installWindowPolicy(debug: boolean, target: EventTarget = window) {
  if (debug) return;

  target.addEventListener("contextmenu", (event) => event.preventDefault(), { capture: true });
  target.addEventListener("keydown", (event) => {
    const keyEvent = event as KeyboardEvent;
    const key = keyEvent.key.toLowerCase();
    const modifier = keyEvent.ctrlKey || keyEvent.metaKey;
    if (key === "f12" || (modifier && keyEvent.shiftKey && ["i", "j", "c", "k"].includes(key)) || (modifier && key === "u")) {
      event.preventDefault();
      event.stopImmediatePropagation();
    }
  }, { capture: true });
}
