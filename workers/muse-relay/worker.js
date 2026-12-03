// muse-relay: Muse からの 1 本のトークンを受け、Access と HA の資格情報を注入して
// https://ha-api.serpent.pp.ua/api/* へ転送する。HA 側の二層認証はそのまま残す。
// 既定は読み取り専用（GET/HEAD）。書き込みは ALLOW_WRITE=true で有効化する。
const TARGET = "https://ha-api.serpent.pp.ua";

function safeEqual(a, b) {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (!url.pathname.startsWith("/api/")) {
      return new Response("not found", { status: 404 });
    }

    const auth = request.headers.get("Authorization") || "";
    if (!safeEqual(auth, `Bearer ${env.RELAY_TOKEN}`)) {
      return new Response("unauthorized", { status: 401 });
    }

    const readOnly = env.ALLOW_WRITE !== "true";
    const method = request.method;
    const allowed = readOnly
      ? ["GET", "HEAD"]
      : ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"];
    if (!allowed.includes(method)) {
      return new Response("method not allowed", { status: 405 });
    }

    const headers = new Headers();
    const ct = request.headers.get("Content-Type");
    if (ct) headers.set("Content-Type", ct);
    const accept = request.headers.get("Accept");
    if (accept) headers.set("Accept", accept);
    headers.set("CF-Access-Client-Id", env.ACCESS_CLIENT_ID);
    headers.set("CF-Access-Client-Secret", env.ACCESS_CLIENT_SECRET);
    headers.set("Authorization", `Bearer ${env.HA_TOKEN}`);

    const init = { method, headers, redirect: "manual" };
    if (!["GET", "HEAD"].includes(method)) {
      init.body = await request.arrayBuffer();
    }

    const res = await fetch(TARGET + url.pathname + url.search, init);
    const out = new Headers(res.headers);
    out.delete("set-cookie");
    out.delete("cf-access-jwt-assertion");
    return new Response(res.body, { status: res.status, headers: out });
  },
};
