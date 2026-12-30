import { hostedMcp } from "../../../mcp/worker/hosted";

export default {
  fetch(req: Request, env: { KV: KVNamespace }, ctx: ExecutionContext) {
    const url = new URL(req.url);
    const request = new Request("https://listtoladle.com" + url.pathname + url.search, req);
    return (
      hostedMcp({
        request,
        ctx,
        kv: env.KV,
        app: async (incoming) => {
          if (incoming.headers.get("Cookie") !== "session=test") return new Response(null, { status: 401 });
          if (incoming.method === "POST") {
            if (incoming.headers.get("Origin") !== "https://listtoladle.com")
              return new Response(null, { status: 403 });
            const body = (await incoming.json()) as {
              expectedTeamId: string;
              action?: string;
              mutations?: { mutationId: string }[];
            };
            if (body.expectedTeamId !== "home") return new Response(null, { status: 409 });
            if (new URL(incoming.url).pathname === "/api/mobile/actions")
              return Response.json({ action: body.action });
            return Response.json({
              acknowledged: [
                { mutationId: body.mutations![0].mutationId, serverEntityId: "new-id", version: 1 },
              ],
              conflicts: [],
            });
          }
          return Response.json({
            user: { id: "fake" },
            activeTeam: { id: "home", name: "Test kitchen" },
            weeks: [],
            groceryItems: [],
            recipes: [],
            recipeBooks: [],
            groceryTemplates: [],
            recipeRelations: [],
            weekRecipes: [],
            versions: [],
          });
        },
      }) ?? new Response(null, { status: 404 })
    );
  },
};
