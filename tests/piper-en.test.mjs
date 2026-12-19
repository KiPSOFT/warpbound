import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { createEnglishVoice } from "../web/piper-en-client.js";

class FakeWorker {
  messages = [];
  terminated = false;
  postMessage(data) { this.messages.push(data); }
  terminate() { this.terminated = true; }
  send(data) { this.onmessage({ data }); }
}

test("English voice warms once, reuses its worker, and sends only the newest queued line", async () => {
  const worker = new FakeWorker();
  let starts = 0;
  const voice = createEnglishVoice({ makeWorker: () => (starts++, worker) });
  voice.preload();
  voice.preload();
  assert.equal(starts, 1);
  assert.deepEqual(worker.messages, [{ type: "init" }]);
  assert.equal(await voice.predict("waiting for model"), null);
  worker.send({ type: "ready" });
  assert.equal(voice.ready, true);

  const first = voice.predict("first");
  voice.cancel();
  const middle = voice.predict("obsolete");
  const final = voice.predict("newest");
  assert.equal(await first, null);
  assert.equal(await middle, null);
  assert.deepEqual(worker.messages.slice(1), [{ type: "speak", id: 1, text: "first" }]);

  worker.send({ type: "audio", id: 444, bytes: new ArrayBuffer(1) });
  assert.equal(worker.messages.length, 2, "foreign replies must not free the active slot");
  worker.send({ type: "audio", id: 1, bytes: new ArrayBuffer(2) });
  assert.deepEqual(worker.messages.at(-1), { type: "speak", id: 3, text: "newest" });
  const audio = new ArrayBuffer(233);
  worker.send({ type: "audio", id: 3, bytes: audio });
  assert.equal(await final, audio);
  assert.equal(worker.terminated, false);
});

test("failed English worker has a fallback, backs off, and retires hung WASM", async () => {
  const workers = [];
  const faults = [];
  const voice = createEnglishVoice({
    makeWorker: () => { const worker = new FakeWorker(); workers.push(worker); return worker; },
    loadTimeout: 20,
    speakTimeout: 20,
    retryDelay: 10_000,
    report: (_, error) => faults.push(error.message),
  });
  voice.preload();
  workers[0].send({ type: "ready" });
  await assert.rejects(voice.predict("hung inference"), /timed out/);
  assert.equal(workers[0].terminated, true);
  assert.equal(voice.ready, false);
  assert.equal(await voice.predict("use speech fallback"), null);
  voice.preload();
  assert.equal(workers.length, 1);
  assert.deepEqual(faults, ["Piper synthesis timed out"]);
});

test("Piper worker reuses Lessac and transfers the audio buffer", async () => {
  let created = 0;
  const results = [];
  const bytes = new ArrayBuffer(44);
  const fixture = {
    WASM_BASE: "https://example.test/piper",
    TtsSession: {
      create: async (options) => {
        created++;
        assert.equal(options.voiceId, "en_US-lessac-medium");
        assert.match(options.wasmPaths.onnxWasm, /1\.27\.0/);
        return {
          predict: async (text) => {
            assert.equal(text, "Dock safely.");
            return { arrayBuffer: async () => bytes };
          },
        };
      },
    },
  };
  const self = { postMessage: (...args) => results.push(args) };
  const source = (await readFile(new URL("../web/piper-en-worker.js", import.meta.url), "utf8"))
    .replace("await import(PIPER_ESM)", "fixture");
  new Function("self", "fixture", source)(self, fixture);
  await self.onmessage({ data: { type: "init" } });
  await self.onmessage({ data: { type: "init" } });
  assert.equal(created, 1);
  assert.deepEqual(results, [[{ type: "ready" }], [{ type: "ready" }]]);
  await self.onmessage({ data: { type: "speak", id: 17, text: "Dock safely." } });
  assert.deepEqual(results.at(-1), [{ type: "audio", id: 17, bytes }, [bytes]]);
});
