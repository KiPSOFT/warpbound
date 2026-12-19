// This module runs in a DedicatedWorkerGlobalScope, not the game window.
const PIPER_ESM = "https://cdn.jsdelivr.net/npm/@mintplex-labs/piper-tts-web@1.0.5/+esm";
const ORT_WASM_BASE = "https://cdn.jsdelivr.net/npm/onnxruntime-web@1.27.0/dist/";
const VOICE = "en_US-lessac-medium";

let sessionPromise;
function session() {
  return sessionPromise ??= (async () => {
    const piper = await import(PIPER_ESM);
    // TtsSession handles the same-origin OPFS model/config cache itself.
    // Do not pre-download: download() does not await its cache writes.
    return piper.TtsSession.create({
      voiceId: VOICE,
      wasmPaths: {
        onnxWasm: ORT_WASM_BASE,
        piperData: `${piper.WASM_BASE}.data`,
        piperWasm: `${piper.WASM_BASE}.wasm`,
      },
    });
  })();
}

self.onmessage = async ({ data }) => {
  if (data?.type === "init") {
    try {
      await session();
      self.postMessage({ type: "ready" });
    } catch (error) {
      self.postMessage({ type: "init-error", message: String(error) });
    }
  } else if (data?.type === "speak") {
    const { id, text } = data;
    try {
      const wav = await (await session()).predict(text);
      const bytes = await wav.arrayBuffer();
      self.postMessage({ type: "audio", id, bytes }, [bytes]);
    } catch (error) {
      self.postMessage({ type: "speak-error", id, message: String(error) });
    }
  }
};
