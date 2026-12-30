# List to Ladle MCP

For ChatGPT and Claude, use the hosted server at `https://listtoladle.com/api/mcp`. See [the connection guide](https://listtoladle.com/mcp) for OAuth setup. The web Worker serves the endpoint, discovery, registration and consent. Choose **Allow full access** to manage planning records, members, preferences, chats, sessions and profile information under your existing permissions. Existing read grants remain read-only until you reconnect and explicitly approve full access. Each grant is bound to the approving session and household. Switching households blocks further reads, and signing out invalidates the underlying session.

Run `pnpm --filter @food-tracker/web exec tsx --test scripts/hosted-mcp/oauth.test.ts` to test the OAuth flow against an isolated local Worker with synthetic data.

## Local stdio clients

A local stdio server for Node 22.23+ using the same HTTP API as Rune. The default target is https://listtoladle.com. No Cloudflare credentials or database access are needed.

From the repository root, run

```sh
pnpm install --frozen-lockfile
pnpm --filter @food-tracker/mcp build
```

Configure a stdio client with the absolute path to the package. For a client that inherits its environment, the configuration looks like this

```json
{
  "mcpServers": {
    "list-to-ladle": {
      "command": "pnpm",
      "args": ["--dir", "/absolute/path/to/food-tracker/apps/mcp", "--silent", "start"]
    }
  }
}
```

Supply these variables to the server process through the client's private environment or secret settings.

| Variable           | Meaning                                                                                                                                                                                                         |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| LADLE_SESSION      | Required. Sign in to the target site, then copy only the value of the `session` cookie from browser developer tools under Storage or Application. Keep the value exactly as stored, including any URL encoding. |
| LADLE_ALLOW_WRITES | Set to `true` to expose write tools. Omit for read-only use.                                                                                                                                                    |
| LADLE_URL          | Optional trusted origin, e.g. `http://localhost:3000`. Use a separate session for each environment.                                                                                                             |

The cookie grants account access. Keep it out of chat, source control and shared config. Read-only mode limits exposed tools, while the cookie retains its original permissions. Restart with a fresh cookie when the session expires.

## Tools

- `list_weeks` returns the active household ID and weeks, optionally filtered by status.
- `search_recipes` searches names, tags, meal types and ingredients. Set `includePublic` to include shared recipes. Both list tools take `offset` and `limit`.
- `get_recipe` reads ingredients, instructions and source details.
- `get_week` returns meals, grocery items and their edit revisions.
- `list_planning_resources` returns recipe books, linked recipes and grocery templates. With writes enabled, use `create_recipe_book`, `link_recipes` and `create_grocery_template` to add them.
- With writes enabled, `create_recipe` saves private recipes and `create_week` creates upcoming weeks. `schedule_meal` schedules one recipe. Add groceries separately with `add_grocery`.
- `set_grocery_checked` and `set_meal_made` take the entry's `id` as `serverEntityId` plus `baseUpdatedAt` and `baseVersion` from `get_week`.

Week and meal dates use noon in the server’s local time zone. Set `TZ` to the household time zone if the host is elsewhere.

Each planning read fetches the active workspace from `GET /api`. Each planning sync write sends one mutation to `POST /api/mobile/sync` with the supplied household ID. The API enforces permissions, household scope and conflict checks. Read again after a conflict or timeout before deciding whether to retry. Repeating a create request can create duplicates.

Run `pnpm --filter @food-tracker/mcp test` for local stdio integration tests with a mock HTTP API.

## Keeping tools current

The launch command rebuilds from the local checkout on every restart. Pull changes and restart the client to refresh tool discovery. Directly running `dist/index.js` uses the last build.

Create tools derive inputs from the same payload schemas used by the web sync handler. The MCP keeps privacy, history, default settings and calendar date handling explicit. The API remains responsible for authorization. Use `get_edit_details` for the revision required to edit or delete a record. Household tools derive from the mobile command union. Other actions share the validated `/api/mobile/actions` contract with the web app. Use `plan_meal` for automatic groceries and preparation scheduling. Passwords, payment confirmation, pending Ladle approvals and final account deletion stay in the app.

The pull request workflow and production deploy job run the MCP suite. It compares actual stdio tool discovery with planning entities and payload fields, checks workspace collection coverage and type compatibility, and exercises representative writes against a local fixture. For a new entity, add the tool, wire its read projection and update the coverage test. Features outside the planning and sync contracts need separate integration.
