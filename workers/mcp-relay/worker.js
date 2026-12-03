// mcp-relay: Gemini アプリ（OAuth 2.1）→ HA MCP（Bearer）を中継する。
// - /register (DCR), /authorize, /token で OAuth 2.1 + PKCE を提供
// - /mcp で MCP StreamableHTTP をプロキシ
// - tools/list と tools/call を許可リストで制限（既定は読み取り専用）
const UPSTREAM_PATH = "/api/mcp";

const ALLOWED_TOOLS = new Set([
  "homeassistant__GetLiveContext",
  "llm__GetDateTime",
  "homeassistant__render_template",
  "homeassistant__search_actions",
  "automation__list_automations",
  "automation__get_config",
  "scene__list_scenes",
  "scene__get_config",
  "script__list_scripts",
  "script__get_config",
  "blueprint__list_blueprints",
  "blueprint__get_blueprint",
  "history__get_history",
  "history__search_statistics",
  "todo__get_items",
  "config__get_core_config",
  "config__get_entity_settings",
  "config__search_integrations",
  "search__search",
  "system_health__get_system_info",
  "trace__list_traces",
  "trace__get_trace",
  "repairs__get_issues",
  "system_log__get_entries",
  // 書き込み（明示的に許可したものだけ）
  "intent__HassTurnOn",
  "intent__HassTurnOff",
  "light__HassLightSet",
  "climate__HassClimateSetTemperature",
  "fan__HassFanSetSpeed",
]);

const enc = new TextEncoder();

function b64url(bytes) {
  let s = "";
  for (const b of new Uint8Array(bytes)) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function b64urlDecode(s) {
  const pad = s.length % 4 ? "=".repeat(4 - (s.length % 4)) : "";
  const raw = atob(s.replace(/-/g, "+").replace(/_/g, "/") + pad);
  const out = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
  return out;
}

async function hmac(secret, data) {
  const key = await crypto.subtle.importKey(
    "raw",
    enc.encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  return b64url(await crypto.subtle.sign("HMAC", key, enc.encode(data)));
}

async function signToken(secret, payload) {
  const body = b64url(enc.encode(JSON.stringify(payload)));
  return `${body}.${await hmac(secret, body)}`;
}

async function verifyToken(secret, token) {
  const [body, sig] = String(token || "").split(".");
  if (!body || !sig) return null;
  const expect = await hmac(secret, body);
  if (expect.length !== sig.length) return null;
  let diff = 0;
  for (let i = 0; i < expect.length; i++) diff |= expect.charCodeAt(i) ^ sig.charCodeAt(i);
  if (diff !== 0) return null;
  try {
    const payload = JSON.parse(new TextDecoder().decode(b64urlDecode(body)));
    if (payload.exp && Date.now() > payload.exp) return null;
    return payload;
  } catch {
    return null;
  }
}

function json(body, status = 200, headers = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json", ...headers },
  });
}

function originOf(request) {
  return new URL(request.url).origin;
}

// ---- OAuth メタデータ -------------------------------------------------------

function authServerMetadata(origin) {
  return {
    issuer: origin,
    authorization_endpoint: `${origin}/authorize`,
    token_endpoint: `${origin}/token`,
    registration_endpoint: `${origin}/register`,
    response_types_supported: ["code"],
    grant_types_supported: ["authorization_code", "refresh_token"],
    code_challenge_methods_supported: ["S256"],
    token_endpoint_auth_methods_supported: ["none", "client_secret_post"],
    scopes_supported: ["mcp"],
  };
}

function protectedResourceMetadata(origin) {
  return {
    resource: origin,
    authorization_servers: [origin],
    scopes_supported: ["mcp"],
    bearer_methods_supported: ["header"],
  };
}

function authorizePage(params, error = "") {
  const hidden = Object.entries(params)
    .map(([k, v]) => `<input type="hidden" name="${k}" value="${escapeHtml(v)}">`)
    .join("\n");
  return new Response(
    `<!doctype html><html lang="ja"><meta charset="utf-8">
<title>mcp-relay 承認</title>
<style>body{font-family:system-ui,sans-serif;max-width:28rem;margin:4rem auto;padding:0 1rem}
input[type=password]{width:100%;padding:.6rem;font-size:1rem}
button{margin-top:1rem;padding:.6rem 1.2rem;font-size:1rem}</style>
<h1>接続の承認</h1>
<p>この MCP サーバへのアクセスを許可します。承認コードを入力してください。</p>
${error ? `<p style="color:#b00">${escapeHtml(error)}</p>` : ""}
<form method="post" action="/authorize">
${hidden}
<label>承認コード <input type="password" name="approval" autofocus></label>
<button type="submit">許可する</button>
</form></html>`,
    { status: error ? 401 : 200, headers: { "Content-Type": "text/html; charset=utf-8" } },
  );
}

function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

// ---- ツール制限 -------------------------------------------------------------

function guardRequest(message) {
  if (Array.isArray(message)) {
    for (const m of message) {
      const err = guardRequest(m);
      if (err) return err;
    }
    return null;
  }
  if (message?.method === "tools/call" && !ALLOWED_TOOLS.has(message.params?.name)) {
    return {
      jsonrpc: "2.0",
      id: message.id ?? null,
      error: { code: -32601, message: `tool not allowed: ${message.params?.name}` },
    };
  }
  return null;
}

function filterResponse(message) {
  if (Array.isArray(message)) return message.map(filterResponse);
  if (message?.result?.tools) {
    message.result.tools = message.result.tools.filter((t) => ALLOWED_TOOLS.has(t.name));
  }
  return message;
}

function filterBody(text, contentType) {
  if (contentType.includes("text/event-stream")) {
    return text
      .split("\n")
      .map((line) => {
        if (!line.startsWith("data: ")) return line;
        try {
          return "data: " + JSON.stringify(filterResponse(JSON.parse(line.slice(6))));
        } catch {
          return line;
        }
      })
      .join("\n");
  }
  try {
    return JSON.stringify(filterResponse(JSON.parse(text)));
  } catch {
    return text;
  }
}

// ---- レート制限 -------------------------------------------------------------

export class RateLimiter {
  constructor(state) {
    this.state = state;
  }
  async fetch(request) {
    const url = new URL(request.url);
    const limit = Number(url.searchParams.get("limit") || 120);
    const windowMs = Number(url.searchParams.get("window") || 10000);
    const now = Date.now();
    let rec = await this.state.storage.get("rec");
    if (!rec || now - rec.start >= windowMs) rec = { start: now, count: 0 };
    rec.count += 1;
    await this.state.storage.put("rec", rec);
    return Response.json({ allowed: rec.count <= limit });
  }
}

async function checkRate(env, ip) {
  try {
    const stub = env.RATE_LIMITER.get(env.RATE_LIMITER.idFromName(ip));
    const res = await stub.fetch("https://rate/check?limit=120&window=10000");
    return (await res.json()).allowed;
  } catch {
    return true;
  }
}

// ---- 本体 -------------------------------------------------------------------

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const origin = originOf(request);
    const ip = request.headers.get("CF-Connecting-IP") || "unknown";

    if (!(await checkRate(env, ip))) {
      return new Response("too many requests", { status: 429 });
    }

    if (url.pathname === "/.well-known/oauth-authorization-server") {
      return json(authServerMetadata(origin));
    }
    if (
      url.pathname === "/.well-known/oauth-protected-resource" ||
      url.pathname === "/.well-known/oauth-protected-resource/mcp"
    ) {
      return json(protectedResourceMetadata(origin));
    }

    if (url.pathname === "/register" && request.method === "POST") {
      const meta = await request.json().catch(() => ({}));
      return json(
        {
          client_id: `mcp-${crypto.randomUUID()}`,
          client_secret: crypto.randomUUID().replace(/-/g, ""),
          client_id_issued_at: Math.floor(Date.now() / 1000),
          token_endpoint_auth_method: "none",
          grant_types: ["authorization_code", "refresh_token"],
          response_types: ["code"],
          redirect_uris: meta.redirect_uris || [],
          scope: "mcp",
        },
        201,
      );
    }

    if (url.pathname === "/authorize") {
      const params =
        request.method === "POST"
          ? Object.fromEntries(await request.formData())
          : Object.fromEntries(url.searchParams);
      if (request.method === "GET") return authorizePage(params);
      if (!env.APPROVAL_CODE || params.approval !== env.APPROVAL_CODE) {
        return authorizePage(params, "承認コードが違います");
      }
      if (params.response_type !== "code" || !params.redirect_uri || !params.code_challenge) {
        return new Response("invalid request", { status: 400 });
      }
      const code = await signToken(env.TOKEN_SECRET, {
        t: "code",
        cid: params.client_id,
        ru: params.redirect_uri,
        cc: params.code_challenge,
        exp: Date.now() + 5 * 60 * 1000,
      });
      const to = new URL(params.redirect_uri);
      to.searchParams.set("code", code);
      if (params.state) to.searchParams.set("state", params.state);
      return Response.redirect(to.toString(), 302);
    }

    if (url.pathname === "/token" && request.method === "POST") {
      const form = await request.formData();
      const grant = form.get("grant_type");
      const secret = env.TOKEN_SECRET;

      if (grant === "authorization_code") {
        const payload = await verifyToken(secret, form.get("code"));
        if (!payload || payload.t !== "code") return json({ error: "invalid_grant" }, 400);
        if (payload.cid !== form.get("client_id")) return json({ error: "invalid_grant" }, 400);
        if (payload.ru !== form.get("redirect_uri")) return json({ error: "invalid_grant" }, 400);
        const verifier = String(form.get("code_verifier") || "");
        const digest = b64url(await crypto.subtle.digest("SHA-256", enc.encode(verifier)));
        if (digest !== payload.cc) return json({ error: "invalid_grant" }, 400);
        const now = Date.now();
        return json({
          access_token: await signToken(secret, { t: "at", cid: payload.cid, exp: now + 3600_000 }),
          token_type: "Bearer",
          expires_in: 3600,
          refresh_token: await signToken(secret, { t: "rt", cid: payload.cid, exp: now + 30 * 86400_000 }),
          scope: "mcp",
        });
      }

      if (grant === "refresh_token") {
        const payload = await verifyToken(secret, form.get("refresh_token"));
        if (!payload || payload.t !== "rt") return json({ error: "invalid_grant" }, 400);
        const now = Date.now();
        return json({
          access_token: await signToken(secret, { t: "at", cid: payload.cid, exp: now + 3600_000 }),
          token_type: "Bearer",
          expires_in: 3600,
          scope: "mcp",
        });
      }
      return json({ error: "unsupported_grant_type" }, 400);
    }

    if (url.pathname === "/mcp") {
      const auth = request.headers.get("Authorization") || "";
      const token = auth.startsWith("Bearer ") ? auth.slice(7) : "";
      const payload = await verifyToken(env.TOKEN_SECRET, token);
      if (!payload || payload.t !== "at") {
        return json(
          { error: "unauthorized" },
          401,
          {
            "WWW-Authenticate": `Bearer resource_metadata="${origin}/.well-known/oauth-protected-resource"`,
          },
        );
      }

      const headers = new Headers();
      for (const h of ["content-type", "accept", "mcp-session-id", "mcp-protocol-version"]) {
        const v = request.headers.get(h);
        if (v) headers.set(h, v);
      }
      headers.set("Authorization", `Bearer ${env.HA_TOKEN}`);
      headers.set("CF-Access-Client-Id", env.ACCESS_CLIENT_ID);
      headers.set("CF-Access-Client-Secret", env.ACCESS_CLIENT_SECRET);

      const init = { method: request.method, headers };
      let bodyText;
      if (!["GET", "HEAD"].includes(request.method)) {
        bodyText = await request.text();
        try {
          const blocked = guardRequest(JSON.parse(bodyText));
          if (blocked) return json(blocked);
        } catch {
          // JSON でない本文はそのまま転送
        }
        init.body = bodyText;
      }

      const upstream = await fetch(env.UPSTREAM + UPSTREAM_PATH + url.search, init);
      const ctype = upstream.headers.get("content-type") || "";
      const text = await upstream.text();
      const out = new Headers();
      out.set("Content-Type", ctype || "application/json");
      out.set("X-Relay-Version", "2");
      const sid = upstream.headers.get("Mcp-Session-Id");
      if (sid) out.set("Mcp-Session-Id", sid);
      return new Response(filterBody(text, ctype), { status: upstream.status, headers: out });
    }

    return new Response("not found", { status: 404 });
  },
};
