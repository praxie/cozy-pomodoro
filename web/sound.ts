/** The two chimes of src-tauri/src/sound.rs. */
let audio: AudioContext | undefined;

/** iPhones only allow sound after a touch, so call this from one. */
export function unlock() {
  audio ??= new AudioContext();
  if (audio.state !== "running") void audio.resume().catch(() => {});
}

const NOTES = { focus: [[0, 523.25], [0.17, 659.25], [0.34, 783.99], [0.55, 1046.5]], rest: [[0, 783.99], [0.22, 659.25]] };

export function chime(kind: keyof typeof NOTES, volume: number) {
  if (!audio || !volume) return;
  const loud = (volume / 100) ** 2 * 0.5;
  for (const [start, pitch] of NOTES[kind]) {
    const at = audio.currentTime + 0.03 + start;
    // A second, softer voice an octave up makes it sound like a bell.
    for (const [times, part] of [[1, 1], [2, 0.25]]) {
      const tone = audio.createOscillator(), gain = audio.createGain();
      tone.frequency.value = pitch * times;
      gain.gain.setValueAtTime(0, at);
      gain.gain.linearRampToValueAtTime(loud * part * 0.6, at + 0.008);
      gain.gain.exponentialRampToValueAtTime(0.0001, at + 1.3 / times);
      tone.connect(gain).connect(audio.destination);
      tone.start(at);
      tone.stop(at + 1.4);
    }
  }
}
