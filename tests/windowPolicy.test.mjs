import assert from "node:assert/strict";
import test from "node:test";
import { installWindowPolicy } from "../src/windowPolicy.ts";

function keyboard(key, modifiers = {}) {
  return Object.assign(new Event("keydown", { cancelable: true }), {
    key, ctrlKey: false, metaKey: false, shiftKey: false, ...modifiers,
  });
}

for (const debug of [true, false]) {
  test(`${debug ? "Debug allows" : "Release blocks"} context menu and developer shortcuts`, () => {
    const target = new EventTarget();
    installWindowPolicy(debug, target);
    const events = [
      new Event("contextmenu", { cancelable: true }),
      keyboard("F12"),
      ...["I", "J", "C", "K"].map(key => keyboard(key, { ctrlKey: true, shiftKey: true })),
      keyboard("i", { metaKey: true, shiftKey: true }),
      keyboard("u", { ctrlKey: true }),
    ];
    for (const event of events) {
      target.dispatchEvent(event);
      assert.equal(event.defaultPrevented, !debug, `${event.type}: ${event.key ?? ""}`);
    }
  });
}

test("Release keeps normal navigation and editing shortcuts", () => {
  const target = new EventTarget();
  installWindowPolicy(false, target);
  for (const event of [keyboard("Tab"), keyboard("Escape"), keyboard("Enter"), keyboard("i"), keyboard("c", { ctrlKey: true })]) {
    target.dispatchEvent(event);
    assert.equal(event.defaultPrevented, false);
  }
});

test("blocked shortcuts do not reach application handlers", () => {
  const target = new EventTarget();
  installWindowPolicy(false, target);
  let handled = false;
  target.addEventListener("keydown", () => { handled = true; });
  target.dispatchEvent(keyboard("F12"));
  assert.equal(handled, false);
});
