import assert from "node:assert/strict";
import test from "node:test";
import { playDeniedSound } from "../src/audio/feedback.ts";

test("denied feedback is brief, throttled, releases audio nodes, and tolerates unavailable audio", async t => {
  const original = globalThis.AudioContext;
  t.after(() => {
    if (original === undefined) delete globalThis.AudioContext;
    else globalThis.AudioContext = original;
  });
  delete globalThis.AudioContext;
  await assert.doesNotReject(playDeniedSound());

  const tones = [];
  let audio;
  let disconnected = 0;
  globalThis.AudioContext = class {
    constructor() { audio = this; this.currentTime = 1; this.state = "suspended"; }
    async resume() { this.state = "running"; }
    createOscillator() {
      const tone = {
        frequency: { setValueAtTime() {}, exponentialRampToValueAtTime() {} },
        connect() {}, disconnect() { disconnected++; },
        start(time) { this.startTime = time; }, stop(time) { this.stopTime = time; },
      };
      tones.push(tone);
      return tone;
    }
    createGain() {
      return {
        gain: { setValueAtTime() {}, linearRampToValueAtTime() {}, exponentialRampToValueAtTime() {} },
        connect() {}, disconnect() { disconnected++; },
      };
    }
  };
  await playDeniedSound();
  assert.equal(audio.state, "running");
  assert.equal(tones.length, 1);
  assert.ok(tones[0].stopTime - tones[0].startTime < 0.15);
  tones[0].onended();
  assert.equal(disconnected, 2);
  await playDeniedSound();
  assert.equal(tones.length, 1, "rapid repeated clicks must not stack sounds");
  audio.currentTime += 0.2;
  await playDeniedSound();
  assert.equal(tones.length, 2);

  audio.state = "suspended";
  audio.resume = async () => { throw new Error("audio blocked"); };
  await assert.doesNotReject(playDeniedSound());
  assert.equal(tones.length, 2);
});
