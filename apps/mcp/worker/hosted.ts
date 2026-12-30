import { OAuthProvider, type OAuthHelpers } from "@cloudflare/workers-oauth-provider";
import { WebStandardStreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/webStandardStreamableHttp.js";
import { z } from "zod";
import { createServer } from "../src/server";

const origin = "https://listtoladle.com";
const path = "/api/mcp";
const authorize = "/oauth/authorize";
const routes = new Set([
  path,
  authorize,
  "/oauth/token",
  "/oauth/register",
  "/.well-known/oauth-authorization-server",
  "/.well-known/oauth-protected-resource",
  "/.well-known/oauth-protected-resource" + path,
]);
const identity = z.object({
  user: z.object({ id: z.string() }),
  activeTeam: z.object({ id: z.string(), name: z.string() }),
});
const grant = z.object({
  full: z.boolean().optional(),
  cookie: z.string(),
  team: z.string(),
  user: z.string(),
});

interface Environment {
  OAUTH_KV: KVNamespace;
  OAUTH_PROVIDER?: OAuthHelpers;
  post: (input: { cookie: string; body: object }) => Promise<Response>;
  workspace: (cookie: string) => Promise<Response>;
  session: (cookie: string) => Promise<Response>;
}

function assistant(uri: string) {
  if (uri === "https://claude.ai/api/mcp/auth_callback") return "Claude";
  if (
    uri === "https://chatgpt.com/connector_platform_oauth_redirect" ||
    /^https:\/\/chatgpt\.com\/connector\/oauth\/[a-zA-Z0-9_-]+$/.test(uri)
  )
    return "ChatGPT";
}

function escapeHtml(value: string) {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function page({ body, headers = new Headers() }: { body: string; headers?: Headers }) {
  headers.set("Content-Type", "text/html; charset=utf-8");
  headers.set("Cache-Control", "no-store");
  headers.set("Referrer-Policy", "strict-origin");
  headers.set(
    "Content-Security-Policy",
    "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'",
  );
  return new Response(
    `<!DOCTYPE html><html lang="en"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Connect List to Ladle</title>
  <style>body{margin:12vh auto;max-width:29rem;padding:1.5rem;font:17px/1.6 system-ui;color:#391f43;background:#fff9ed}h1{font:2.3rem Georgia}button,a{display:inline-block;border:none;padding:.8rem 1.2rem;font:inherit;border-radius:.6rem;background:#391f43;color:white;cursor:pointer}button{display:block;margin:12px 0;width:100%}button+button{background:#ecdfed;color:#391f43}</style><main>List to Ladle${body}</main></html>`,
    { headers },
  );
}

async function consent(request: Request, env: Environment) {
  const oauth = env.OAUTH_PROVIDER!;
  const cookie = request.headers.get("cookie")?.match(/(?:^|;\s*)(session=[^;\s]+)/)?.[1];
  const url = new URL(request.url);
  if (request.method === "GET") {
    const auth = await oauth.parseAuthRequest(request);
    const name = assistant(auth.redirectUri);
    if (!name || !auth.codeChallenge || auth.codeChallengeMethod !== "S256")
      return new Response("Unsupported client or missing PKCE", { status: 400 });
    const session = cookie && (await env.session(cookie));
    if (!session || session.status === 401) {
      const redirect = encodeURIComponent(authorize + url.search);
      return page({
        body: `<h1>Connect ${name}</h1><p>Sign in to choose whether to share your household’s meal plans.</p><a href="/sign-in?redirect=${redirect}">Continue to List to Ladle</a>`,
      });
    }
    if (!session.ok)
      return new Response("Select a household in List to Ladle, then reconnect.", { status: 403 });
    const { activeTeam, user } = identity.parse(await session.json());
    const { headers, handle } = await oauth.beginConsent(auth);
    return page({
      headers,
      body: `<h1>Connect ${name}?</h1><p>Choose what ${name} can do for <strong>${escapeHtml(activeTeam.name)}</strong> until you sign out or this session expires.</p>
      <p><strong>Full access</strong> includes creating, sharing and deleting recipes, plans and groceries. It also allows managing members and invitations, settings, connected services, your profile, sessions and chats, and using your AI budget, subject to your permissions.</p>
      <p><strong>Read only</strong> lets ${name} view recipes, plans and grocery lists.</p>
      <form method="post" action="${authorize}">
      <input type="hidden" name="handle" value="${escapeHtml(handle)}">
      <input type="hidden" name="team" value="${escapeHtml(activeTeam.id)}">
      <input type="hidden" name="user" value="${escapeHtml(user.id)}">
      <button name="decision" value="full">Allow full access</button><button name="decision" value="allow">Allow read access only</button><button name="decision" value="deny">Cancel</button></form>`,
    });
  }
  if (request.method !== "POST" || request.headers.get("origin") !== origin || !cookie)
    return new Response(null, { status: 403 });
  const form = await request.formData();
  const handle = String(form.get("handle"));
  const full = form.get("decision") === "full";
  if (!full && form.get("decision") !== "allow") {
    const { headers } = await oauth.denyConsent(request, handle);
    return new Response(null, { status: 303, headers });
  }
  const session = await env.session(cookie);
  if (!session.ok) return new Response("Sign in again and retry.", { status: 401 });
  const { activeTeam, user } = identity.parse(await session.json());
  if (activeTeam.id !== form.get("team") || user.id !== form.get("user"))
    return new Response("Household changed. Reconnect.", { status: 409 });
  const { request: auth, headers } = await oauth.approveConsent(request, handle);
  const { redirectTo } = await oauth.completeAuthorization({
    request: auth,
    userId: user.id,
    metadata: { team: activeTeam.id },
    scope: [
      "planning:read",
      ...(full ? ["ladle:full"] : []),
      ...auth.scope.filter((s) => s === "offline_access"),
    ],
    props: { full, cookie, team: activeTeam.id, user: user.id },
  });
  headers.set("Location", redirectTo);
  return new Response(null, { status: 303, headers });
}

const provider = new OAuthProvider<Environment>({
  apiRoute: path,
  authorizeEndpoint: authorize,
  tokenEndpoint: "/oauth/token",
  clientRegistrationEndpoint: "/oauth/register",
  scopesSupported: ["planning:read", "ladle:full", "offline_access"],
  requiredScopes: ["planning:read"],
  resourceMetadata: { resource: origin + path, authorization_servers: [origin] },
  accessTokenTTL: 3600,
  refreshTokenTTL: 30 * 86400,
  clientRegistrationTTL: 90 * 86400,
  clientRegistrationCallback({ clientMetadata }) {
    const urls = clientMetadata.redirect_uris;
    if (
      !Array.isArray(urls) ||
      !urls.length ||
      !urls.every((uri) => typeof uri === "string" && assistant(uri))
    )
      return { code: "invalid_redirect_uri", description: "Use the ChatGPT or Claude callback." };
  },
  defaultHandler: {
    async fetch(request, env) {
      if (new URL(request.url).pathname !== authorize) return new Response(null, { status: 404 });
      try {
        return await consent(request, env);
      } catch {
        return new Response("This connection request is invalid or expired. Restart from your assistant.", {
          status: 400,
        });
      }
    },
  },
  apiHandler: {
    async fetch(request, env, ctx) {
      if (request.method !== "POST") return new Response(null, { status: 405, headers: { Allow: "POST" } });
      const { cookie, user, team, full } = grant.parse(ctx.props);
      // Both the consent record and the current token must allow writes, including on refresh.
      const auth = z.object({ auth: z.object({ scope: z.array(z.string()) }) }).parse(ctx).auth;
      const writes = full === true && auth.scope.includes("ladle:full");
      const server = createServer({
        writes,
        request: async (body) => {
          if (body) {
            if (!writes || !("expectedTeamId" in body) || body.expectedTeamId !== team)
              throw new Error("This connection cannot act on that household.");
            // Both POST handlers recheck the active session and expectedTeamId before dispatch.
            return env.post({ cookie, body });
          }
          const snapshot = await env.workspace(cookie);
          if (!snapshot.ok) throw new Error("Sign in to List to Ladle and reconnect your assistant.");
          const data: unknown = await snapshot.json();
          const { activeTeam, user: owner } = identity.parse(data);
          if (activeTeam.id !== team || owner.id !== user)
            throw new Error("Household changed. Reconnect List to Ladle.");
          return Response.json(data);
        },
      });
      const transport = new WebStandardStreamableHTTPServerTransport({
        sessionIdGenerator: undefined,
        enableJsonResponse: true,
      });
      await server.connect(transport);
      try {
        return await transport.handleRequest(request);
      } finally {
        await server.close();
      }
    },
  },
});

export function hostedMcp({
  request,
  kv,
  ctx,
  app,
}: {
  request: Request;
  kv: KVNamespace;
  ctx: ExecutionContext;
  app: (req: Request) => Promise<Response>;
}) {
  const url = new URL(request.url);
  if (!routes.has(url.pathname)) return;
  if (url.origin !== origin) return new Response(null, { status: 404 });
  // Older clients start at the origin instead of following the path-specific challenge.
  if (url.pathname === "/.well-known/oauth-protected-resource") {
    url.pathname += path;
    request = new Request(url, request);
  }
  const read = (path: string) => (cookie: string) =>
    app(new Request(origin + path, { headers: { Cookie: cookie } }));
  return provider.fetch(
    request,
    {
      OAUTH_KV: kv,
      session: read("/api/mobile/session"),
      workspace: read("/api"),
      post: ({ cookie, body }) =>
        app(
          new Request(origin + ("action" in body ? "/api/mobile/actions" : "/api/mobile/sync"), {
            method: "POST",
            headers: { Cookie: cookie, Origin: origin, "Content-Type": "application/json" },
            body: JSON.stringify(body),
          }),
        ),
    },
    ctx,
  );
}
