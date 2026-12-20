let context: AudioContext | undefined;
let nextAllowedAt = 0;

function getContext() {
  if (!context || context.state === "closed") {
    context = new AudioContext();
    nextAllowedAt = 0;
  }
  return context;
}

export async function playDeniedSound() {
  if (typeof AudioContext === "undefined") return;
  try {
    const context = getContext();
    if (context.state === "suspended") await context.resume();
    const now = context.currentTime;
    if (now < nextAllowedAt) return;
    nextAllowedAt = now + 0.14;

    const tone = context.createOscillator();
    const volume = context.createGain();
    tone.type = "triangle";
    tone.frequency.setValueAtTime(180, now);
    tone.frequency.exponentialRampToValueAtTime(100, now + 0.1);
    volume.gain.setValueAtTime(0, now);
    volume.gain.linearRampToValueAtTime(0.12, now + 0.008);
    volume.gain.exponentialRampToValueAtTime(0.001, now + 0.12);
    tone.connect(volume);
    volume.connect(context.destination);
    tone.onended = () => { tone.disconnect(); volume.disconnect(); };
    tone.start(now);
    tone.stop(now + 0.13);
  } catch {
    // Audio availability must not affect chess interaction.
  }
}

// 两次落点配合墨印和斩击。用同一段采样调度，避免定时器造成节奏漂移。
export function playCheckmateSound() {
  if (typeof AudioContext === "undefined") return;
  try {
    const audio = getContext();
    const buffer = audio.createBuffer(1, Math.ceil(audio.sampleRate * 2), audio.sampleRate);
    const samples = buffer.getChannelData(0);
    const tau = 2 * Math.PI;
    let low = 0;
    for (let i = 0; i < samples.length; i++) {
      const time = i / audio.sampleRate;
      const noise = Math.random() * 2 - 1;
      low += .15 * (noise - low);
      const stamp = time - .148;
      const slash = time - .902;
      if (stamp >= 0) {
        const drum = Math.sin(tau * (88 * stamp + 5 * (1 - Math.exp(-27 * stamp))));
        samples[i] = .46 * drum * Math.exp(-10 * stamp) + .28 * noise * Math.exp(-70 * stamp);
      }
      if (slash > -.25 && slash < 0) {
        samples[i] += low * .58 * (1 + 4 * slash) ** 3;
      }
      if (slash >= 0) {
        const impact = Math.sin(tau * (54 * slash + 7 * (1 - Math.exp(-30 * slash))));
        const ring = Math.sin(tau * 924 * slash) + .55 * Math.sin(tau * 1463 * slash);
        samples[i] += .54 * impact * Math.exp(-7 * slash) + .32 * noise * Math.exp(-32 * slash)
          + .085 * ring * Math.exp(-5 * slash);
      }
    }
    const source = audio.createBufferSource();
    source.buffer = buffer;
    source.connect(audio.destination);
    source.onended = () => source.disconnect();
    if (audio.state === "suspended") void audio.resume().catch(() => source.disconnect());
    source.start();
    return () => source.stop();
  } catch {
    // 静音或音频设备不可用时，动画仍正常播放。
  }
}
