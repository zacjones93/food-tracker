export const clients = {
  chatgpt: {
    name: "ChatGPT",
    method: "Secure MCP Tunnel",
    requirement:
      "You need permission to add custom MCP servers in ChatGPT and manage tunnels on the OpenAI Platform. Keep the tunnel running while you chat.",
    docs: "https://developers.openai.com/api/docs/guides/secure-mcp-tunnels",
    steps: [
      {
        title: "Create a private tunnel",
        body: "Follow the OpenAI tunnel guide to install tunnel-client and create a tunnel associated with your ChatGPT workspace. Only use a private workspace and tunnel you control. Anyone who can call this server uses your household session.",
      },
      {
        title: "Start the tunnel",
        body: "Have the owner supply CONTROL_PLANE_API_KEY privately in the tunnel process environment. Replace TUNNEL_ID and the absolute paths below. Use paths without spaces for this example.",
        code: String.raw`tunnel-client init --sample sample_mcp_stdio_local \
  --profile ladle --tunnel-id TUNNEL_ID \
  --mcp-command "/absolute/path/to/node --env-file=/private/ladle.env /absolute/path/to/food-tracker/apps/mcp/dist/index.js"
tunnel-client doctor --profile ladle --explain
tunnel-client run --profile ladle`,
      },
      {
        title: "Add the server in ChatGPT",
        body: "On ChatGPT web, open Plugins, choose + and then Add custom MCP server. Name it List to Ladle and select your tunnel. The local process handles authentication. Keep the connection private and do not publish it to a team.",
      },
    ],
  },
  claude: {
    name: "Claude Desktop",
    method: "Local configuration",
    requirement:
      "Use the Claude desktop app on Mac or Windows. This local connection is available on this computer only. Claude.ai and mobile require a remote server.",
    docs: "https://modelcontextprotocol.io/docs/develop/connect-local-servers",
    steps: [
      {
        title: "Open Claude’s configuration",
        body: "In Claude Desktop, open Settings → Developer → Edit Config. Back up claude_desktop_config.json. Merge the list-to-ladle entry into the existing mcpServers object and preserve all other settings.",
        code: JSON.stringify(
          {
            mcpServers: {
              "list-to-ladle": {
                command: "/absolute/path/to/node",
                args: [
                  "--env-file=/private/ladle.env",
                  "/absolute/path/to/food-tracker/apps/mcp/dist/index.js",
                ],
              },
            },
          },
          null,
          2,
        ),
      },
      {
        title: "Restart Claude Desktop",
        body: "Replace the example paths with absolute paths on this computer. Use forward slashes for Windows paths in JSON. Save the file, quit Claude completely and reopen it. Check for List to Ladle in the tools menu of a new chat.",
      },
    ],
  },
};

export type Client = keyof typeof clients;

export function selectClient(value: unknown): Client {
  return value === "claude" ? "claude" : "chatgpt";
}

interface Step {
  title: string;
  body: string;
  code?: string;
}

export const testPrompt =
  "Use List to Ladle to list my meal planning weeks. Tell me which household is active. Don’t change anything.";

export function setupSteps(client: Client): Step[] {
  return [
    {
      title: "Build the local server",
      body: "Use Node.js 22.23 or later and pnpm 9.15.9. Reuse an existing food-tracker checkout if available. Run the last two commands from its root after pulling updates.",
      code: `git clone https://github.com/zacjones93/food-tracker.git
cd food-tracker
pnpm install --frozen-lockfile
pnpm --filter @food-tracker/mcp build`,
    },
    {
      title: "Let the owner sign in privately",
      body: "The owner signs in at https://listtoladle.com and opens the browser’s developer tools under Application or Storage → Cookies. They save only the session cookie value, exactly as stored, in a file named ladle.env outside the repository, readable only by them. Use the format below. Never ask for, read or print the cookie in chat. Keep LADLE_ALLOW_WRITES unset.",
      code: "LADLE_SESSION=REPLACE_PRIVATELY",
    },
    ...clients[client].steps,
    {
      title: "Check the connection",
      body: "Verify that list_weeks is available and the active household is correct. If authentication expires, the owner can refresh the private cookie file and restart the connection.",
      code: testPrompt,
    },
  ];
}

export function agentGuide(client: Client) {
  const { name, method, requirement, docs } = clients[client];
  return [
    `# Connect List to Ladle to ${name} with ${method}`,
    "Help me set up this read-only MCP connection on my computer. Check prerequisites first. Pause for me to enter secrets privately and approve account changes. Never inspect secrets or overwrite existing connections. If you lack local access, walk me through the steps.",
    requirement,
    ...setupSteps(client).map(({ title, body, code }, i) =>
      [`## ${i + 1}. ${title}`, body, code && ["```", code, "```"].join("\n")].filter(Boolean).join("\n\n"),
    ),
    `Official setup guide — ${docs}`,
  ].join("\n\n");
}
