let context: AudioContext | undefined;
let nextAllowedAt = 0;

export async function playDeniedSound() {
  if (typeof AudioContext === "undefined") return;
  try {
    if (!context || context.state === "closed") {
      context = new AudioContext();
      nextAllowedAt = 0;
    }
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
