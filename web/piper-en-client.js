// Keep the game/render thread free of Piper WASM and ONNX. One request may be
// synthesizing, and only the latest waiting utterance survives an interruption.
export function createEnglishVoice({
  makeWorker = () => new Worker(new URL("./piper-en-worker.js", import.meta.url), { type: "module" }),
  loadTimeout = 90_000,
  speakTimeout = 30_000,
  retryDelay = 15_000,
  report = console.warn.bind(console),
} = {}) {
  let worker = null;
  let ready = false;
  let retryAt = 0;
  let timer = null;
  let active = null;
  let next = null;
  let id = 0;

  function clearDeadline() {
    clearTimeout(timer);
    timer = null;
  }

  function failed(error) {
    clearDeadline();
    worker?.terminate();
    worker = null;
    ready = false;
    retryAt = Date.now() + retryDelay;
    active?.reject(error);
    next?.reject(error);
    active = next = null;
    report("[Warpbound TTS] Piper EN worker unavailable:", error);
  }

  function sendNext() {
    if (!ready || active || !next) return;
    active = next;
    next = null;
    try {
      worker.postMessage({ type: "speak", id: active.id, text: active.text });
      timer = setTimeout(() => failed(new Error("Piper synthesis timed out")), speakTimeout);
    } catch (error) {
      failed(error);
    }
  }

  function preload() {
    if (worker || Date.now() < retryAt) return;
    try {
      const instance = makeWorker();
      worker = instance;
      instance.onmessage = ({ data }) => {
        if (worker !== instance) return;
        if (data?.type === "ready" && !ready) {
          clearDeadline();
          ready = true;
          sendNext();
        } else if (data?.type === "init-error") {
          failed(new Error(data.message || "Piper initialization failed"));
        } else if (active && data?.id === active.id &&
                   (data.type === "audio" || data.type === "speak-error")) {
          clearDeadline();
          const request = active;
          active = null;
          if (data.type === "audio" && data.bytes instanceof ArrayBuffer) {
            request.resolve(data.bytes);
          } else {
            request.reject(new Error(data.message || "Piper synthesis failed"));
          }
          sendNext();
        }
      };
      instance.onerror = (event) => {
        if (worker === instance) failed(new Error(event.message || "Piper worker failed"));
      };
      instance.onmessageerror = () => {
        if (worker === instance) failed(new Error("Invalid Piper worker message"));
      };
      instance.postMessage({ type: "init" });
      timer = setTimeout(() => failed(new Error("Piper initialization timed out")), loadTimeout);
    } catch (error) {
      failed(error);
    }
  }

  return {
    preload,
    get ready() { return ready; },
    cancel() {
      next?.resolve(null);
      next = null;
      // Running synchronous WASM cannot be interrupted inside this worker.
      // Discard the reply and reuse the warmed session for the next phrase.
      active?.resolve(null);
    },
    predict(text) {
      if (!ready) return Promise.resolve(null);
      next?.resolve(null);
      return new Promise((resolve, reject) => {
        next = { id: ++id, text, resolve, reject };
        sendNext();
      });
    },
  };
}
