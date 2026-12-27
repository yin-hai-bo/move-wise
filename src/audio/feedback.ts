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

function playBuffer(duration: number, render: (samples: Float32Array, rate: number) => void) {
  if (!level || typeof AudioContext === "undefined") return;
  try {
    const { context: audio, master } = getOutput();
    const buffer = audio.createBuffer(1, Math.ceil(audio.sampleRate * duration), audio.sampleRate);
    render(buffer.getChannelData(0), audio.sampleRate);
    const source = audio.createBufferSource();
    source.buffer = buffer;
    source.connect(master);
    source.onended = () => source.disconnect();
    if (audio.state === "suspended") void audio.resume().catch(() => source.disconnect());
    source.start();
    return () => source.stop();
  } catch {
    // 音频设备不可用时，棋局仍正常进行。
  }
}

export function playLiftSound() {
  playBuffer(0.05, (samples, rate) => {
    const damping = 1 - Math.exp(-2 * Math.PI * 3400 / rate);
    let contact = 0;
    for (let i = 0; i < samples.length; i++) {
      const t = i / rate;
      contact += damping * (Math.random() * 2 - 1 - contact);
      const envelope = Math.min(t / 0.004, 1) * Math.exp(-115 * t);
      samples[i] = envelope * (0.13 * contact + 0.06 * Math.sin(2 * Math.PI * 760 * t));
    }
  });
}

export function playMoveSound(kind: "move" | "capture") {
  const capture = kind === "capture";
  playBuffer(capture ? 0.29 : 0.075, (samples, rate) => {
    if (!capture) {
      // 棋子边缘先触板，几毫秒后底面贴实，棋盘的低频振动迅速衰减。
      const settle = 0.005 + Math.random() * 0.003;
      const damping = 1 - Math.exp(-2 * Math.PI * 3200 / rate);
      let contact = 0;
      for (let i = 0; i < samples.length; i++) {
        const t = i / rate;
        const dt = t - settle;
        contact += damping * (Math.random() * 2 - 1 - contact);
        samples[i] = 0.4 * contact * Math.exp(-580 * t);
        if (dt < 0) continue;
        const board = Math.sin(2 * Math.PI * 185 * dt) + 0.55 * Math.sin(2 * Math.PI * 507 * dt);
        samples[i] += 0.58 * contact * Math.exp(-240 * dt) + 0.25 * board * Math.exp(-145 * dt);
      }
      return;
    }

    function knock(delay: number, frequency: number, gain: number) {
      const start = Math.round(delay * rate);
      for (let i = start; i < samples.length; i++) {
        const t = (i - start) / rate;
        const phase = 2 * Math.PI * frequency * t;
        const click = (Math.random() * 2 - 1) * Math.exp(-420 * t);
        const wood = Math.sin(phase) * Math.exp(-55 * t) + 0.55 * Math.sin(2.71 * phase) * Math.exp(-105 * t);
        samples[i] += gain * (wood + 0.75 * click);
      }
    }

    // 破风声在击中时骤停，低音快速下坠，随后是两声渐弱的碎裂声。
    const hit = 0.045;
    knock(hit, 355, 0.25);
    knock(hit + 0.014, 1240, 0.14);
    knock(hit + 0.039, 830, 0.08);
    let wind = 0;
    for (let i = 0; i < samples.length; i++) {
      const t = i / rate - hit;
      const noise = Math.random() * 2 - 1;
      if (t < 0) {
        const rise = 1 + t / hit;
        wind += (0.08 + 0.36 * rise) * (noise - wind);
        samples[i] = 0.32 * wind * rise ** 2;
      } else {
        const impact = Math.sin(2 * Math.PI * (88 * t + 3.2 * (1 - Math.exp(-85 * t))));
        const crack = noise * Math.exp(-145 * t);
        samples[i] = Math.tanh(samples[i]! + 0.48 * impact * Math.exp(-29 * t) + 0.38 * crack);
      }
    }
  });
}

// 两次落点配合动画。用同一段采样调度，避免定时器造成节奏漂移。
export function playFinishSound(reason: FinishReason) {
  return playBuffer(2, (samples, rate) => {
    const trapped = reason === "stalemate";
    const tau = 2 * Math.PI;
    let low = 0;
    for (let i = 0; i < samples.length; i++) {
      const time = i / rate;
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
  });
}
