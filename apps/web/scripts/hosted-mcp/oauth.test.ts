import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { unstable_dev } from "wrangler";
import test from "node:test";
test("OAuth consent grants read-only access to the approved household", async (t) => {
  const worker = await unstable_dev("scripts/hosted-mcp/fixture.ts", {
    config: "scripts/hosted-mcp/wrangler.json",
    local: true,
    persist: false,
    experimental: { disableExperimentalWarning: true },
  });
  t.after(() => worker.stop());
  const url = "http://" + worker.address + ":" + worker.port;
  const origin = "https://listtoladle.com",
    resource = origin + "/api/mcp";
  const redirect_uri = "https://claude.ai/api/mcp/auth_callback";
  const json = { "Content-Type": "application/json" };
  const post = ({
    path,
    body,
    headers = {},
  }: {
    path: string;
    body: BodyInit;
    headers?: Record<string, string>;
  }) => fetch(url + path, { method: "POST", body, headers, redirect: "manual" });
  assert.equal((await fetch(url + "/api/mcp")).status, 401);
  assert.equal(
    (await (await fetch(url + "/.well-known/oauth-protected-resource/api/mcp")).json()).resource,
    resource,
  );
  const registration = await post({
    path: "/oauth/register",
    body: JSON.stringify({
      client_name: "Test",
      redirect_uris: [redirect_uri],
      token_endpoint_auth_method: "none",
      grant_types: ["authorization_code", "refresh_token"],
    }),
    headers: json,
  });
  const { client_id } = await registration.json();
  assert.ok(client_id);
  const code_verifier = randomBytes(32).toString("base64url");
  const code_challenge = createHash("sha256").update(code_verifier).digest("base64url");
  const authorize =
    "/oauth/authorize?" +
    new URLSearchParams({
      client_id,
      redirect_uri,
      response_type: "code",
      scope: "planning:read offline_access",
      resource,
      code_challenge,
      code_challenge_method: "S256",
      state: "abc",
    });
  const page = await fetch(url + authorize, { headers: { cookie: "session=test" } });
  const html = await page.text();
  assert.match(html, /Test kitchen/);
  const cookie = "session=test; " + page.headers.get("set-cookie")!.split(";")[0];
  const form = new URLSearchParams({
    handle: html.match(/name="handle" value="([^"]+)/)![1],
    decision: "allow",
    team: "home",
    user: "fake",
  });
  const accepted = await post({ path: "/oauth/authorize", body: form, headers: { cookie, origin } });
  assert.equal(accepted.status, 303);
  const code = new URL(accepted.headers.get("location")!).searchParams.get("code")!;
  const token = await post({
    path: "/oauth/token",
    body: new URLSearchParams({
      client_id,
      code,
      code_verifier,
      redirect_uri,
      resource,
      grant_type: "authorization_code",
    }),
  });
  const data = await token.json();
  assert.ok(data.access_token);
  for (const method of ["initialize", "tools/list", "tools/call"]) {
    const res = await post({
      path: "/api/mcp",
      body: JSON.stringify({
        id: 1,
        jsonrpc: "2.0",
        method,
        params:
          method === "initialize"
            ? { protocolVersion: "2025-06-18", clientInfo: { name: "test", version: "1" }, capabilities: {} }
            : method === "tools/call"
              ? { name: "list_weeks", arguments: {} }
              : {},
      }),
      headers: {
        ...json,
        accept: "application/json, text/event-stream",
        authorization: "Bearer " + data.access_token,
      },
    });
    const text = await res.text();
    assert.equal(res.status, 200);
    if (method === "tools/list") assert.equal(JSON.parse(text).result.tools.length, 5);
    if (method === "tools/call") assert.match(text, /Test kitchen/);
  }
});
