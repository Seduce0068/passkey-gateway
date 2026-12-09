// Regression tests for muse-relay token guards.
// Run with: node --test workers/muse-relay/worker.auth.test.js
// No network calls: read-only mode returns 405 before upstream fetch.

import test from "node:test";
import assert from "node:assert/strict";

import worker from "./worker.js";

function request(headers = {}, method = "POST") {
  return {
    url: "https://example.test/api/test",
    method,
    headers: { get: (name) => headers[name] ?? null },
    arrayBuffer: async () => new ArrayBuffer(0),
  };
}

const env = {
  RELAY_TOKEN: "valid-token",
  ALLOW_WRITE: "false",
  RATE_LIMITER: {
    idFromName: () => "id",
    get: () => ({
      fetch: async () => Response.json({ allowed: true }),
    }),
  },
  ACCESS_CLIENT_ID: "client",
  ACCESS_CLIENT_SECRET: "secret",
  HA_TOKEN: "ha-token",
};

test("muse-relay rejects undefined token binding", async () => {
  const res = await worker.fetch(
    request({ Authorization: "Bearer undefined" }),
    { ...env, RELAY_TOKEN: undefined },
  );
  assert.equal(res.status, 401);
});

test("muse-relay rejects empty token binding", async () => {
  const res = await worker.fetch(
    request({ Authorization: "Bearer " }),
    { ...env, RELAY_TOKEN: "" },
  );
  assert.equal(res.status, 401);
});

test("muse-relay rejects wrong token", async () => {
  const res = await worker.fetch(request({ Authorization: "Bearer wrong" }), env);
  assert.equal(res.status, 401);
});

test("muse-relay accepts valid token and enforces read-only mode", async () => {
  const res = await worker.fetch(request({ Authorization: "Bearer valid-token" }), env);
  assert.equal(res.status, 405);
});
