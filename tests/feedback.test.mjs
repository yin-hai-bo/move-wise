import assert from "node:assert/strict";
import test from "node:test";
import { applySoundSettings, playDeniedSound, playFinishSound, playLiftSound, playMoveSound, playVolumePreview } from "../src/audio/feedback.ts";

test("all effects share live volume and skip playback when muted or at zero", async t => {
  const original = globalThis.AudioContext;
  t.after(() => {
    applySoundSettings({ soundEnabled: true, soundVolume: 100 });
    if (original === undefined) delete globalThis.AudioContext;
    else globalThis.AudioContext = original;
    audio.state = "closed";
  });
  let audio;
  const connections = [];
  let starts = 0;
  const node = () => ({
    connect(target) { connections.push(target); },
    start() { starts++; }, stop() {}, disconnect() {},
  });
  globalThis.AudioContext = class {
    constructor() { audio = this; this.currentTime = 1; this.sampleRate = 100; }
    createBuffer(_, length) { return { getChannelData: () => new Float32Array(length) }; }
    createBufferSource() { return node(); }
    createOscillator() { return { ...node(), frequency: { setValueAtTime() {}, exponentialRampToValueAtTime() {} } }; }
    createGain() { return { ...node(), gain: { setValueAtTime() {}, linearRampToValueAtTime() {}, exponentialRampToValueAtTime() {} } }; }
  };
  playFinishSound("checkmate");
  const master = connections[1];
  assert.equal(master.gain.value, 1);
  applySoundSettings({ soundEnabled: true, soundVolume: 35 });
  assert.equal(master.gain.value, 0.35);
  await playDeniedSound();
  assert.equal(connections.at(-1), master);
  assert.equal(starts, 2);
  await playVolumePreview();
  assert.equal(connections.at(-1), master);
  assert.equal(starts, 3);
  for (const kind of ["move", "capture"]) {
    playMoveSound(kind);
    assert.equal(connections.at(-1), master);
  }
  playLiftSound();
  assert.equal(connections.at(-1), master);
  assert.equal(starts, 6);
  for (const settings of [{ soundEnabled: false, soundVolume: 35 }, { soundEnabled: true, soundVolume: 0 }]) {
    applySoundSettings(settings);
    assert.equal(master.gain.value, 0);
    audio.currentTime++;
    await playDeniedSound();
    playFinishSound("stalemate");
    await playVolumePreview();
    playMoveSound("move");
    playMoveSound("capture");
    playLiftSound();
    assert.equal(starts, 6);
  }
  applySoundSettings({ soundEnabled: true, soundVolume: 35 });
  playFinishSound("stalemate");
  assert.equal(master.gain.value, 0.35);
  assert.equal(starts, 7);
});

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
