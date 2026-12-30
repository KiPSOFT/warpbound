// Client-side Neural TTS + WebAudio Radio DSP for WARPBOUND:
// - Turkish (TR): wite-tech/clarvia-tts-tiny (21 MB ONNX, 24 kHz, 10 natural TR voices, Apache-2.0)
// - English (EN): Piper en_US-lessac-medium (ONNX via piper-tts-web)
// Models are cached in browser storage on first load; falls back to Web Speech API while loading.
import { createEnglishVoice } from "./piper-en-client.js";

const ORT_ESM = "https://cdn.jsdelivr.net/npm/onnxruntime-web@1.27.0/dist/ort.min.mjs";
const ORT_WASM_BASE = "https://cdn.jsdelivr.net/npm/onnxruntime-web@1.27.0/dist/";
const CLARVIA_URL = "https://huggingface.co/wite-tech/clarvia-tts-tiny/resolve/main/onnx/model.onnx";
const CACHE_NAME = "warpbound-tts-v1";

// Exact 56-symbol inventory of wite-tech/clarvia-tts-tiny
const CLARVIA_SYMBOLS = [
  "<pad>", "<bos>", "<eos>", "<sp>", "<unk>",
  ",", ".", "?", "!", ";", ":", '"', "'", "(", ")", "—", "…",
  "p", "b", "t", "d", "k", "ɡ", "c", "ɟ", "f", "v", "s", "z", "ʃ", "ʒ", "h",
  "m", "n", "ŋ", "l", "ɫ", "ɾ", "j", "tʃ", "dʒ",
  "a", "e", "i", "ɯ", "o", "ø", "u", "y",
  "aː", "eː", "iː", "oː", "øː", "uː", "yː",
];
const SYM_ID = Object.fromEntries(CLARVIA_SYMBOLS.map((s, i) => [s, i]));
const PUNCT_SET = new Set([",", ".", "?", "!", ";", ":", '"', "'", "(", ")", "—", "…"]);
const VOWEL_MAP = { a: "a", e: "e", i: "i", ı: "ɯ", o: "o", ö: "ø", u: "u", ü: "y", â: "a", î: "i", û: "u" };
const FRONT_VOWELS = new Set(["e", "i", "ö", "ü", "î"]);
const CONS_MAP = {
  b: "b", c: "dʒ", ç: "tʃ", d: "d", f: "f", h: "h", j: "ʒ",
  m: "m", n: "n", p: "p", r: "ɾ", s: "s", ş: "ʃ", t: "t", v: "v", y: "j", z: "z",
};
const FOREIGN_MAP = { w: "v", x: "ks", q: "k" };
const CLITICS = new Set(["ve", "ile", "de", "da", "ki", "mi", "mı", "mu", "mü"]);

function trLower(s) {
  return s.replace(/İ/g, "i").replace(/I/g, "ı").toLowerCase();
}

function trNumberToWords(numStr) {
  const n = parseInt(numStr, 10);
  if (!Number.isFinite(n) || n < 0 || n > 9999) return numStr;
  if (n === 0) return "sıfır";
  const ones = ["", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz"];
  const tens = ["", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan"];
  const parts = [];
  const th = Math.floor(n / 1000);
  const hu = Math.floor((n % 1000) / 100);
  const te = Math.floor((n % 100) / 10);
  const on = n % 10;
  if (th) parts.push(th === 1 ? "bin" : `${ones[th]} bin`);
  if (hu) parts.push(hu === 1 ? "yüz" : `${ones[hu]} yüz`);
  if (te) parts.push(tens[te]);
  if (on) parts.push(ones[on]);
  return parts.join(" ");
}

function trWordToPhones(rawWord) {
  let w = "";
  for (const ch of trLower(rawWord)) {
    if (VOWEL_MAP[ch] || CONS_MAP[ch] || ch === "k" || ch === "g" || ch === "l" || ch === "ğ") {
      w += ch;
    } else if (FOREIGN_MAP[ch]) {
      w += FOREIGN_MAP[ch];
    }
  }
  if (!w) return [];
  const ctxVowel = (i) => {
    if (i + 1 < w.length && VOWEL_MAP[w[i + 1]]) return w[i + 1];
    if (i + 2 < w.length && (w[i + 1] === "r" || w[i + 1] === "l") && VOWEL_MAP[w[i + 2]]) return w[i + 2];
    for (let j = i - 1; j >= 0; j--) if (VOWEL_MAP[w[j]]) return w[j];
    for (let j = i + 1; j < w.length; j++) if (VOWEL_MAP[w[j]]) return w[j];
    return "e";
  };
  const phones = [];
  for (let i = 0; i < w.length; i++) {
    const ch = w[i];
    if (VOWEL_MAP[ch]) {
      let p = VOWEL_MAP[ch];
      if ((ch === "â" || ch === "î" || ch === "û") && p !== "ɯ") p += "ː";
      phones.push(p);
    } else if (ch === "ğ") {
      const prevV = i > 0 ? w[i - 1] : "";
      const nextV = i + 1 < w.length ? w[i + 1] : "";
      if (FRONT_VOWELS.has(prevV) && FRONT_VOWELS.has(nextV)) {
        phones.push("j");
      } else {
        for (let k = phones.length - 1; k >= 0; k--) {
          if (Object.values(VOWEL_MAP).includes(phones[k])) {
            if (phones[k] !== "ɯ") phones[k] += "ː";
            break;
          }
        }
        if (nextV && prevV && VOWEL_MAP[nextV] === VOWEL_MAP[prevV]) i++;
      }
    } else if (ch === "k" || ch === "g" || ch === "l") {
      const front = FRONT_VOWELS.has(ctxVowel(i)) || (i + 1 < w.length && (w[i + 1] === "â" || w[i + 1] === "û"));
      if (ch === "k") phones.push(front ? "c" : "k");
      else if (ch === "g") phones.push(front ? "ɟ" : "ɡ");
      else phones.push(front ? "l" : "ɫ");
    } else if (ch === "n" && i + 1 < w.length && (w[i + 1] === "k" || w[i + 1] === "g")) {
      phones.push("ŋ");
    } else if (CONS_MAP[ch]) {
      phones.push(CONS_MAP[ch]);
    }
  }
  const stress = new Array(phones.length).fill(0);
  if (!CLITICS.has(w)) {
    // Primary stress on last vowel (standard Turkish prosody)
    for (let k = phones.length - 1; k >= 0; k--) {
      if (phones[k].endsWith("ː") || Object.values(VOWEL_MAP).includes(phones[k])) {
        stress[k] = 1;
        break;
      }
    }
  }
  return phones.map((p, idx) => [p, stress[idx]]);
}

function phonemizeTurkish(text) {
  let clean = String(text || "").replace(/\s+/g, " ").trim();
  if (!clean) return null;
  clean = clean.replace(/\b(\d{1,4})\b/g, (_, d) => trNumberToWords(d));
  if (!/[.!?…]$/.test(clean)) clean += ".";
  const tokens = clean.match(/[A-Za-zÇĞİÖŞÜçğıöşüâîûÂÎÛ]+|[,.\?!;:"'()—…]/g);
  if (!tokens) return null;

  const ids = [SYM_ID["<bos>"]];
  const stress = [0];
  let lastWasPhone = false;
  for (const tok of tokens) {
    if (PUNCT_SET.has(tok)) {
      const pid = SYM_ID[tok];
      if (pid !== undefined && ids[ids.length - 1] !== pid) {
        ids.push(pid);
        stress.push(0);
      }
      lastWasPhone = false;
      continue;
    }
    const wordPhones = trWordToPhones(tok);
    if (!wordPhones.length) continue;
    if (lastWasPhone) {
      ids.push(SYM_ID["<sp>"]);
      stress.push(0);
    }
    for (const [p, st] of wordPhones) {
      const id = SYM_ID[p];
      if (id !== undefined) {
        ids.push(id);
        stress.push(st);
      }
    }
    lastWasPhone = true;
  }
  ids.push(SYM_ID["<eos>"]);
  stress.push(0);
  if (ids.length <= 2) return null;
  return { ids, stress };
}

let ortMod = null;
let clarviaSession = null;
let clarviaPromise = null;
const englishVoice = createEnglishVoice();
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

const unlockWebAudio = () => {
  getAudioCtx();
};
window.addEventListener("pointerdown", unlockWebAudio, { once: true, passive: true });
window.addEventListener("touchstart", unlockWebAudio, { once: true, passive: true });

async function ensureOrt() {
  if (ortMod) return ortMod;
  const m = await import(/* @vite-ignore */ ORT_ESM);
  if (m?.env?.wasm) {
    m.env.wasm.wasmPaths = ORT_WASM_BASE;
    m.env.wasm.numThreads = 1;
  }
  ortMod = m;
  return m;
}

async function fetchCachedBytes(url) {
  if ("caches" in window) {
    try {
      const cache = await caches.open(CACHE_NAME);
      const hit = await cache.match(url);
      if (hit) return new Uint8Array(await hit.arrayBuffer());
      const res = await fetch(url);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      await cache.put(url, res.clone());
      return new Uint8Array(await res.arrayBuffer());
    } catch {}
  }
  const res = await fetch(url);
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return new Uint8Array(await res.arrayBuffer());
}

function ensureClarviaTr() {
  if (clarviaSession) return Promise.resolve(clarviaSession);
  if (clarviaPromise) return clarviaPromise;
  clarviaPromise = (async () => {
    try {
      console.info("[Warpbound TTS] Loading Clarvia Turkish neural voice (21 MB)...");
      const [ort, bytes] = await Promise.all([ensureOrt(), fetchCachedBytes(CLARVIA_URL)]);
      clarviaSession = await ort.InferenceSession.create(bytes, {
        executionProviders: ["wasm"],
      });
      console.info("[Warpbound TTS] Clarvia Turkish 24 kHz neural voice ready.");
      return clarviaSession;
    } catch (err) {
      console.warn("[Warpbound TTS] Clarvia TR init failed:", err);
      clarviaPromise = null;
      return null;
    }
  })();
  return clarviaPromise;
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
      osc.frequency.setValueAtTime(230, now);
      osc.frequency.exponentialRampToValueAtTime(135, now + 0.11);
      g.gain.setValueAtTime(0.055, now);
      g.gain.exponentialRampToValueAtTime(0.001, now + 0.12);
    } else if (role === "npc") {
      osc.type = "sine";
      osc.frequency.setValueAtTime(880, now);
      osc.frequency.setValueAtTime(1180, now + 0.045);
      g.gain.setValueAtTime(0.045, now);
      g.gain.exponentialRampToValueAtTime(0.001, now + 0.10);
    } else {
      osc.type = "triangle";
      osc.frequency.setValueAtTime(660, now);
      osc.frequency.exponentialRampToValueAtTime(990, now + 0.065);
      g.gain.setValueAtTime(0.03, now);
      g.gain.exponentialRampToValueAtTime(0.001, now + 0.075);
    }
    osc.connect(g);
    g.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + 0.13);
  } catch {}
}

function stopCurrent() {
  speakSeq += 1;
  englishVoice.cancel();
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
    u.rate = role === "kragor" ? 0.90 : 1.02;
    u.pitch = role === "kragor" ? 0.68 : 1.0;
    u.volume = 0.85;
    const voices = synth.getVoices();
    const exact = voices.find((v) => v.lang.toLowerCase() === (en ? "en-us" : "tr-tr"));
    const loose = voices.find((v) => v.lang.toLowerCase().startsWith(target));
    if (exact || loose) u.voice = exact || loose;
    const ctx = getAudioCtx();
    if (ctx) playBeep(ctx, role);
    synth.speak(u);
  } catch {}
}

function playBufferWithDsp(buf, role, playbackRate, seq) {
  const ctx = getAudioCtx();
  if (!ctx || seq !== speakSeq) return;
  playBeep(ctx, role);
  const src = ctx.createBufferSource();
  src.buffer = buf;
  src.playbackRate.value = playbackRate;

  let tail = src;
  if (role === "kragor" || role === "npc") {
    const hp = ctx.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = role === "kragor" ? 220 : 300;
    const lp = ctx.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.value = role === "kragor" ? 2600 : 3400;
    tail.connect(hp);
    hp.connect(lp);
    tail = lp;
    if (role === "kragor") {
      const shaper = ctx.createWaveShaper();
      shaper.curve = makeDistortionCurve(12);
      tail.connect(shaper);
      tail = shaper;
    }
  } else {
    const hp = ctx.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = 110;
    tail.connect(hp);
    tail = hp;
  }

  const gain = ctx.createGain();
  gain.gain.value = 0.92;
  tail.connect(gain);
  gain.connect(ctx.destination);

  currentSource = src;
  src.onended = () => {
    if (currentSource === src) currentSource = null;
  };
  src.start(ctx.currentTime + 0.08);
}

async function speakClarviaTr(text, role, seq) {
  const session = clarviaSession;
  if (!session || !ortMod) return false;
  const ph = phonemizeTurkish(text);
  if (!ph) return false;
  const n = ph.ids.length;
  const voiceIdx = role === "kragor" ? 0 : role === "npc" ? 1 : 2; // male_1, male_2, female_1
  const speed = role === "kragor" ? 0.94 : role === "npc" ? 1.0 : 1.02;
  const pitchShift = role === "kragor" ? -2.6 : 0.0;
  const pitchRange = role === "kragor" ? 1.15 : 1.0;

  const feeds = {
    tokens: new ortMod.Tensor("int64", BigInt64Array.from(ph.ids, BigInt), [1, n]),
    stress: new ortMod.Tensor("int64", BigInt64Array.from(ph.stress, BigInt), [1, n]),
    voice: new ortMod.Tensor("int64", BigInt64Array.from([BigInt(voiceIdx)]), [1]),
    speed: new ortMod.Tensor("float32", new Float32Array([speed]), [1]),
    pitch_shift: new ortMod.Tensor("float32", new Float32Array([pitchShift]), [1]),
    pitch_range: new ortMod.Tensor("float32", new Float32Array([pitchRange]), [1]),
  };
  const out = await session.run(feeds);
  if (seq !== speakSeq) return true;
  const raw = out.audio?.data;
  if (!raw || raw.length === 0) return false;
  let peak = 0;
  for (let i = 0; i < raw.length; i++) {
    const a = Math.abs(raw[i]);
    if (a > peak) peak = a;
  }
  const norm = peak > 0.96 ? 0.96 / peak : 1.0;
  const ctx = getAudioCtx();
  if (!ctx || seq !== speakSeq) return true;
  const buf = ctx.createBuffer(1, raw.length, 24000);
  const ch = buf.getChannelData(0);
  for (let i = 0; i < raw.length; i++) ch[i] = raw[i] * norm;
  playBufferWithDsp(buf, role, 1.0, seq);
  return true;
}

const ttsBootTime = performance.now();
const WARMUP_MIN_AGE_MS = 18000;
let warmupTimer = null;
let warmupTask = null;

function scheduleIdleWarmup(fn) {
  warmupTask = fn;
  if (warmupTimer !== null) return;
  const runWhenVisibleIdle = () => {
    warmupTimer = null;
    if (document.visibilityState !== "visible") {
      const onVisible = () => {
        if (document.visibilityState === "visible") {
          document.removeEventListener("visibilitychange", onVisible);
          if (warmupTask) scheduleIdleWarmup(warmupTask);
        }
      };
      document.addEventListener("visibilitychange", onVisible);
      return;
    }
    const task = warmupTask;
    warmupTask = null;
    if (!task) return;
    if (typeof window.requestIdleCallback === "function") {
      window.requestIdleCallback(() => {
        if (document.visibilityState === "visible") task();
      }, { timeout: 5000 });
    } else {
      setTimeout(() => {
        if (document.visibilityState === "visible") task();
      }, 250);
    }
  };
  const remaining = Math.max(0, WARMUP_MIN_AGE_MS - (performance.now() - ttsBootTime));
  warmupTimer = setTimeout(runWhenVisibleIdle, remaining);
}

window.warpboundTts = {
  preload(en) {
    scheduleIdleWarmup(() => {
      if (en) englishVoice.preload();
      else ensureClarviaTr();
    });
  },
  stop() {
    stopCurrent();
  },
  speak(text, en, role = "computer") {
    if (!text) return;
    stopCurrent();
    const seq = speakSeq;
    const isEn = Boolean(en);

    if (!isEn) {
      if (!clarviaSession) {
        scheduleIdleWarmup(() => ensureClarviaTr());
        speakFallback(text, false, role);
        return;
      }
      speakClarviaTr(text, role, seq).catch((err) => {
        console.warn("[Warpbound TTS] Clarvia TR predict failed:", err);
        if (seq === speakSeq) speakFallback(text, false, role);
      });
      return;
    }

    if (!englishVoice.ready) {
      scheduleIdleWarmup(() => englishVoice.preload());
      speakFallback(text, true, role);
      return;
    }
    (async () => {
      try {
        const wav = await englishVoice.predict(text);
        if (seq !== speakSeq) return;
        if (!wav) {
          speakFallback(text, true, role);
          return;
        }
        const ctx = getAudioCtx();
        if (!ctx || seq !== speakSeq) return;
        const buf = await ctx.decodeAudioData(wav);
        if (seq !== speakSeq) return;
        const rate = role === "kragor" ? 0.85 : role === "npc" ? 0.99 : 1.03;
        playBufferWithDsp(buf, role, rate, seq);
      } catch (err) {
        console.warn("[Warpbound TTS] Piper EN predict failed:", err);
        if (seq === speakSeq) speakFallback(text, true, role);
      }
    })();
  },
};

try {
  if (localStorage.getItem("warpbound_tts") !== "0") {
    const isEn = localStorage.getItem("warpbound_lang") === "en";
    scheduleIdleWarmup(() => {
      if (isEn) englishVoice.preload();
      else ensureClarviaTr();
    });
  }
} catch {}
