import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { createServer } from "./server.js";

const session = process.env.LADLE_SESSION;
if (!session || /[;\s]/.test(session)) {
  throw new Error("Set LADLE_SESSION to the session cookie value only.");
}
const origin = new URL(process.env.LADLE_URL ?? "https://listtoladle.com");
if (
  origin.protocol !== "https:" &&
  !(origin.protocol === "http:" && ["localhost", "127.0.0.1"].includes(origin.hostname))
) {
  throw new Error("LADLE_URL requires HTTPS outside localhost.");
}
const server = createServer({
  writes: process.env.LADLE_ALLOW_WRITES === "true",
  request: async (body) =>
    fetch(origin.origin + (body ? ("action" in body ? "/api/mobile/actions" : "/api/mobile/sync") : "/api"), {
      method: body ? "POST" : "GET",
      headers: { Cookie: "session=" + session, Origin: origin.origin, "Content-Type": "application/json" },
      body: body ? JSON.stringify(body) : undefined,
      redirect: "error",
      signal: AbortSignal.timeout(30000),
    }),
});
await server.connect(new StdioServerTransport());
