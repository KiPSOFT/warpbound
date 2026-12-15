// Client-side Piper ONNX Neural TTS + WebAudio Radio DSP for WARPBOUND (TR + EN).
// Caches ONNX voices in browser OPFS on first use; falls back cleanly to Web Speech API while loading.
const PIPER_ESM = "https://cdn.jsdelivr.net/npm/@mintplex-labs/piper-tts-web@1.0.5/+esm";
const ORT_WASM_BASE = "https://cdn.jsdelivr.net/npm/onnxruntime-web@1.27.0/dist/";
const VOICE_TR = "tr_TR-fettah-medium";
const VOICE_EN = "en_US-lessac-medium";

let piperMod = null;
let piperInitPromise = null;
const readyVoices = new Set();
const loadingVoices = new Map();
const sessions = new Map();
let audioCtx = null;
let currentSource = null;
let speakSeq = 0;

function getAudioCtx() {
  if (!audioCtx) {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (Ctx) audioCtx = new Ctx();
  }
  if (audioCtx && audioCtx.state === "suspended") {
    audioCtx.resume().catch(() => {});
  }
  return audioCtx;
}

async function ensurePiper() {
  if (piperMod) return piperMod;
  if (!piperInitPromise) {
    piperInitPromise = import(/* @vite-ignore */ PIPER_ESM)
      .then((m) => {
        piperMod = m;
        return m;
      })
      .catch((err) => {
        console.warn("[Warpbound TTS] Piper ESM load failed:", err);
        piperInitPromise = null;
        return null;
      });
  }
  return piperInitPromise;
}

function ensureVoice(en) {
  const voiceId = en ? VOICE_EN : VOICE_TR;
  if (readyVoices.has(voiceId)) return Promise.resolve(true);
  if (loadingVoices.has(voiceId)) return loadingVoices.get(voiceId);
  const p = (async () => {
    const m = await ensurePiper();
    if (!m || typeof m.stored !== "function") return false;
    try {
      const stored = await m.stored();
      if (!Array.isArray(stored) || !stored.includes(voiceId)) {
        console.info(`[Warpbound TTS] Downloading Piper voice ${voiceId}...`);
        await m.download(voiceId);
      }
      if (!sessions.has(voiceId)) {
        const session = await m.TtsSession.create({
          voiceId,
          wasmPaths: {
            onnxWasm: ORT_WASM_BASE,
            piperData: `${m.WASM_BASE}.data`,
            piperWasm: `${m.WASM_BASE}.wasm`,
          },
        });
        sessions.set(voiceId, session);
      }
      readyVoices.add(voiceId);
      console.info(`[Warpbound TTS] Piper neural session ${voiceId} ready.`);
      return true;
    } catch (err) {
      console.warn(`[Warpbound TTS] Piper voice ${voiceId} init failed:`, err);
      return false;
    } finally {
      loadingVoices.delete(voiceId);
    }
  })();
  loadingVoices.set(voiceId, p);
  return p;
}

function makeDistortionCurve(amount) {
  const n = 256;
  const curve = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const x = (i * 2) / n - 1;
    curve[i] = ((3 + amount) * x * 20 * (Math.PI / 180)) / (Math.PI + amount * Math.abs(x));
  }
  return curve;
}

function playBeep(ctx, role) {
  try {
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    if (role === "kragor") {
      osc.type = "sawtooth";
      osc.frequency.setValueAtTime(240, now);
      osc.frequency.exponentialRampToValueAtTime(140, now + 0.11);
      g.gain.setValueAtTime(0.06, now);
      g.gain.exponentialRampToValueAtTime(0.001, now + 0.12);
    } else if (role === "npc") {
      osc.type = "sine";
      osc.frequency.setValueAtTime(880, now);
      osc.frequency.setValueAtTime(1180, now + 0.045);
      g.gain.setValueAtTime(0.05, now);
      g.gain.exponentialRampToValueAtTime(0.001, now + 0.10);
    } else {
      osc.type = "triangle";
      osc.frequency.setValueAtTime(660, now);
      osc.frequency.exponentialRampToValueAtTime(990, now + 0.07);
      g.gain.setValueAtTime(0.035, now);
      g.gain.exponentialRampToValueAtTime(0.001, now + 0.08);
    }
    osc.connect(g);
    g.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + 0.13);
  } catch {}
}

function stopCurrent() {
  speakSeq += 1;
  if (currentSource) {
    try {
      currentSource.stop();
    } catch {}
    currentSource = null;
  }
  try {
    if (window.speechSynthesis) window.speechSynthesis.cancel();
  } catch {}
}

function speakFallback(text, en, role) {
  const synth = window.speechSynthesis;
  if (!synth) return;
  try {
    synth.cancel();
    const u = new SpeechSynthesisUtterance(text);
    const target = en ? "en" : "tr";
    u.lang = en ? "en-US" : "tr-TR";
    if (role === "kragor") {
      u.rate = 0.90;
      u.pitch = 0.65;
      u.volume = 0.92;
    } else if (role === "npc") {
      u.rate = 1.02;
      u.pitch = 0.96;
      u.volume = 0.85;
    } else {
      u.rate = 1.06;
      u.pitch = 1.02;
      u.volume = 0.82;
    }
    const voices = synth.getVoices();
    const exact = voices.find((v) => v.lang.toLowerCase() === (en ? "en-us" : "tr-tr"));
    const loose = voices.find((v) => v.lang.toLowerCase().startsWith(target));
    if (exact || loose) u.voice = exact || loose;
    const ctx = getAudioCtx();
    if (ctx) playBeep(ctx, role);
    synth.speak(u);
  } catch {}
}

async function playWavWithDsp(wavBlob, role, seq) {
  const ctx = getAudioCtx();
  if (!ctx || seq !== speakSeq) return;
  const arr = await wavBlob.arrayBuffer();
  if (seq !== speakSeq) return;
  const buf = await ctx.decodeAudioData(arr);
  if (seq !== speakSeq) return;

  playBeep(ctx, role);
  const src = ctx.createBufferSource();
  src.buffer = buf;
  src.playbackRate.value = role === "kragor" ? 0.83 : role === "npc" ? 0.99 : 1.05;

  let tail = src;
  if (role === "kragor" || role === "npc") {
    const hp = ctx.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = role === "kragor" ? 260 : 340;
    const lp = ctx.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.value = role === "kragor" ? 2100 : 2800;
    tail.connect(hp);
    hp.connect(lp);
    tail = lp;
    if (role === "kragor") {
      const shaper = ctx.createWaveShaper();
      shaper.curve = makeDistortionCurve(18);
      tail.connect(shaper);
      tail = shaper;
    }
  } else {
    const hp = ctx.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = 150;
    const peak = ctx.createBiquadFilter();
    peak.type = "peaking";
    peak.frequency.value = 2500;
    peak.gain.value = 3.0;
    tail.connect(hp);
    hp.connect(peak);
    tail = peak;
  }

  const gain = ctx.createGain();
  gain.gain.value = role === "kragor" ? 0.92 : 0.86;
  tail.connect(gain);
  gain.connect(ctx.destination);

  currentSource = src;
  src.onended = () => {
    if (currentSource === src) currentSource = null;
  };
  src.start(ctx.currentTime + 0.08);
}

window.warpboundTts = {
  preload(en) {
    ensureVoice(Boolean(en));
  },
  stop() {
    stopCurrent();
  },
  speak(text, en, role = "computer") {
    if (!text) return;
    stopCurrent();
    const seq = speakSeq;
    const voiceId = en ? VOICE_EN : VOICE_TR;

    // Start background download if not cached yet, and speak immediately via fallback so zero delay!
    if (!readyVoices.has(voiceId)) {
      ensureVoice(Boolean(en));
      speakFallback(text, Boolean(en), role);
      return;
    }

    (async () => {
      try {
        const session = sessions.get(voiceId);
        if (!session || seq !== speakSeq) {
          if (seq === speakSeq) speakFallback(text, Boolean(en), role);
          return;
        }
        const wav = await session.predict(text);
        if (seq !== speakSeq || !wav) return;
        await playWavWithDsp(wav, role, seq);
      } catch (err) {
        console.warn("[Warpbound TTS] Piper predict failed, using fallback:", err);
        if (seq === speakSeq) speakFallback(text, Boolean(en), role);
      }
    })();
  },
};

// Preload active language Piper model quietly after page boot so neural voice is ready quickly.
try {
  if (localStorage.getItem("warpbound_tts") !== "0") {
    const isEn = localStorage.getItem("warpbound_lang") === "en";
    setTimeout(() => ensureVoice(isEn), 1200);
  }
} catch {}
