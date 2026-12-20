import type { FinishReason } from "../chess/board";

export interface SoundSettings {
  soundEnabled: boolean;
  soundVolume: number;
}

let output: { context: AudioContext; master: GainNode } | undefined;
let level = 1;
let nextAllowedAt = 0;

export function applySoundSettings({ soundEnabled, soundVolume }: SoundSettings) {
  level = soundEnabled ? soundVolume / 100 : 0;
  if (output) output.master.gain.value = level;
}

function getOutput() {
  if (!output || output.context.state === "closed") {
    const context = new AudioContext();
    const master = context.createGain();
    master.gain.value = level;
    master.connect(context.destination);
    output = { context, master };
    nextAllowedAt = 0;
  }
  return output;
}

export function playDeniedSound() {
  return playTone("denied");
}

export function playVolumePreview() {
  return playTone("preview");
}

async function playTone(kind: "denied" | "preview") {
  if (!level || typeof AudioContext === "undefined") return;
  try {
    const { context, master } = getOutput();
    if (context.state === "suspended") await context.resume();
    if (!level) return;
    const now = context.currentTime;
    if (kind === "denied") {
      if (now < nextAllowedAt) return;
      nextAllowedAt = now + 0.14;
    }

    const tone = context.createOscillator();
    const volume = context.createGain();
    const duration = kind === "preview" ? 0.35 : 0.12;
    if (kind === "preview") {
      tone.type = "sine";
      tone.frequency.setValueAtTime(660, now);
    } else {
      tone.type = "triangle";
      tone.frequency.setValueAtTime(180, now);
      tone.frequency.exponentialRampToValueAtTime(100, now + 0.1);
    }
    volume.gain.setValueAtTime(0, now);
    volume.gain.linearRampToValueAtTime(0.12, now + 0.008);
    volume.gain.exponentialRampToValueAtTime(0.001, now + duration);
    tone.connect(volume);
    volume.connect(master);
    tone.onended = () => { tone.disconnect(); volume.disconnect(); };
    tone.start(now);
    tone.stop(now + duration + 0.01);
  } catch {
    // Audio availability must not affect chess interaction.
  }
}

// 两次落点配合动画。用同一段采样调度，避免定时器造成节奏漂移。
export function playFinishSound(reason: FinishReason) {
  if (!level || typeof AudioContext === "undefined") return;
  try {
    const { context: audio, master } = getOutput();
    const buffer = audio.createBuffer(1, Math.ceil(audio.sampleRate * 2), audio.sampleRate);
    const trapped = reason === "stalemate";
    const samples = buffer.getChannelData(0);
    const tau = 2 * Math.PI;
    let low = 0;
    for (let i = 0; i < samples.length; i++) {
      const time = i / audio.sampleRate;
      const noise = Math.random() * 2 - 1;
      low += .15 * (noise - low);
      const stamp = time - (trapped ? .24 : .148);
      const hit = time - (trapped ? .58 : .902);
      if (stamp >= 0) {
        const drum = Math.sin(tau * (88 * stamp + 5 * (1 - Math.exp(-27 * stamp))));
        samples[i] = .46 * drum * Math.exp(-10 * stamp) + .28 * noise * Math.exp(-70 * stamp);
      }
      if (!trapped && hit > -.25 && hit < 0) {
        samples[i] += low * .58 * (1 + 4 * hit) ** 3;
      }
      if (hit >= 0) {
        const impact = Math.sin(tau * (54 * hit + 7 * (1 - Math.exp(-30 * hit))));
        // 困毙用下沉的铜钟声，绝杀用较高的刀鸣。
        const ring = trapped
          ? Math.sin(tau * 175 * hit) + .7 * Math.sin(tau * 467 * hit)
          : Math.sin(tau * 924 * hit) + .55 * Math.sin(tau * 1463 * hit);
        samples[i] += .54 * impact * Math.exp(-7 * hit) + .32 * noise * Math.exp(-32 * hit)
          + ring * (trapped ? .13 * Math.exp(-3.5 * hit) : .085 * Math.exp(-5 * hit));
      }
    }
    const source = audio.createBufferSource();
    source.buffer = buffer;
    source.connect(master);
    source.onended = () => source.disconnect();
    if (audio.state === "suspended") void audio.resume().catch(() => source.disconnect());
    source.start();
    return () => source.stop();
  } catch {
    // 静音或音频设备不可用时，动画仍正常播放。
  }
}
