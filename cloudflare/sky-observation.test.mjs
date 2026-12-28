import { test } from "node:test";
import assert from "node:assert/strict";
import { skyObservation, OBSERVATION_PERIOD, OBSERVATION_DURATION } from "./sky-observation.js";
const world = { allSystems: { merkez: {}, kusak: {}, sinir: {}, karanlik_kusak: {}, newly_discovered: {} } };

test("independent ephemeris rotates real systems and all kinds, with quiet intervals", () => {
  const systems = new Set(), kinds = new Set();
  for (let slot = 200; slot < 224; slot++) {
    const start = slot * OBSERVATION_PERIOD;
    const active = skyObservation(null, world, start + 1);
    assert.equal(active.started_unix, start);
    assert.equal(active.expires_unix, start + OBSERVATION_DURATION);
    assert.ok(Object.hasOwn(world.allSystems, active.sky_event.system_id));
    systems.add(active.sky_event.system_id); kinds.add(active.sky_event.kind);
    assert.deepEqual(active, skyObservation({ title: "Raid", expires_unix: start + OBSERVATION_PERIOD }, world, start + 20));
    assert.deepEqual(active, skyObservation(null, {...world, allSystems: {...world.allSystems, discovered_mid_event:{}}}, start + 40));
    const quiet = skyObservation(null, world, active.expires_unix + 1);
    assert.ok(quiet.started_unix > active.expires_unix + 1);
    assert.equal(quiet.started_unix, start + OBSERVATION_PERIOD);
    assert.deepEqual(quiet, skyObservation(null, world, quiet.started_unix));
    assert.deepEqual(Object.keys(active).sort(), ["expires_unix","sky_event","started_unix","title","title_en"]);
  }
  assert.equal(systems.size, 3); assert.equal(kinds.size, 3);
});

test("approved active sky event retains priority and expires without changing strategic state", () => {
  const now = 90000;
  const event = { title: "AI event", started_unix: now-1800, expires_unix: now+1800,
    sky_event: { system_id:"newly_discovered", kind:"comet_passage", system_name:"Yeni" } };
  const copy = structuredClone(event);
  assert.deepEqual(skyObservation(event, world, now), event);
  assert.deepEqual(event, copy);
  assert.notDeepEqual(skyObservation(event, world, event.expires_unix), event);
  assert.notDeepEqual(skyObservation({...event, sky_event: {system_id:"missing", kind:"comet_passage"}}, world, now), event);
  assert.equal(skyObservation(null, world, NaN), null);
});
