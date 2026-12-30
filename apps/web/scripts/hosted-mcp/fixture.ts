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
