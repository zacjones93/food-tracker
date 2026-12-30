import "server-only";
import { agentGuide, selectClient } from "../guide";

export function GET(request: Request) {
  const client = selectClient(new URL(request.url).searchParams.get("client"));
  return new Response(agentGuide(client), {
    headers: { "Content-Type": "text/markdown; charset=utf-8" },
  });
}
