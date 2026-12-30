import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { unstable_dev } from "wrangler";
import test from "node:test";
for (const decision of ["allow", "full"])
  test("OAuth consent limits access to the approved household: " + decision, async (t) => {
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
    assert.match(html, /Allow full access/);
    const cookie = "session=test; " + page.headers.get("set-cookie")!.split(";")[0];
    const form = new URLSearchParams({
      handle: html.match(/name="handle" value="([^"]+)/)![1],
      decision,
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
    const full = decision === "full";
    assert.equal(data.scope.includes("ladle:full"), full);
    async function call({ name, teamId }: { name: string; teamId: string }) {
      const response = await post({
        path: "/api/mcp",
        headers: {
          ...json,
          accept: "application/json, text/event-stream",
          authorization: "Bearer " + data.access_token,
        },
        body: JSON.stringify({
          jsonrpc: "2.0",
          id: 2,
          method: "tools/call",
          params: {
            name,
            arguments: { teamId, ...(name === "add_grocery" ? { weekId: "w", name: "Milk" } : {}) },
          },
        }),
      });
      return response.json();
    }
    const write = await call({ name: "add_grocery", teamId: "home" });
    assert.equal(JSON.stringify(write).includes("new-id"), full);
    assert.equal(
      JSON.stringify(await call({ name: "get_household", teamId: "home" })).includes("action"),
      full,
    );
    if (full) {
      const other = await call({ name: "add_grocery", teamId: "other" });
      assert.equal(other.result.isError, true);
      assert.match(JSON.stringify(other), /cannot act on that household/);
    }
    for (const method of ["initialize", "tools/list", "tools/call"]) {
      const res = await post({
        path: "/api/mcp",
        body: JSON.stringify({
          id: 1,
          jsonrpc: "2.0",
          method,
          params:
            method === "initialize"
              ? {
                  protocolVersion: "2025-06-18",
                  clientInfo: { name: "test", version: "1" },
                  capabilities: {},
                }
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
      if (method === "tools/list") {
        const tools = JSON.parse(text).result.tools;
        t.diagnostic("Discovered " + tools.length + " tools");
        if (full) assert.ok(tools.some((tool: { name: string }) => tool.name === "delete_recipe"));
        else assert.equal(tools.length, 5);
      }
      if (method === "tools/call") assert.match(text, /Test kitchen/);
    }
    if (full) {
      const refresh = await post({
        path: "/oauth/token",
        body: new URLSearchParams({
          client_id,
          grant_type: "refresh_token",
          refresh_token: data.refresh_token,
          scope: "planning:read",
          resource,
        }),
      });
      const reduced = await refresh.json();
      assert.equal(reduced.scope, "planning:read");
      data.access_token = reduced.access_token;
      const denied = await call({ name: "add_grocery", teamId: "home" });
      assert.doesNotMatch(JSON.stringify(denied), /new-id/);
      assert.match(JSON.stringify(denied), /not found|unknown tool/i);
    }
  });
