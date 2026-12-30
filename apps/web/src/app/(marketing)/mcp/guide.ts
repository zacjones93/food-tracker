export const serverUrl = "https://listtoladle.com/api/mcp";

export const clients = {
  chatgpt: {
    name: "ChatGPT",
    method: "Add a custom MCP server",
    requirement:
      "Use ChatGPT on the web with permission to add custom MCP servers. If the option is missing, ask your workspace admin to enable it.",
    docs: "https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt",
    steps: [
      {
        title: "Open Plugins in ChatGPT",
        body: "Go to ChatGPT → Plugins. Select + and choose Add custom MCP server. In the older Apps interface, use Create app under Settings → Apps.",
      },
      {
        title: "Add List to Ladle",
        body: "Enter List to Ladle for the name. Paste this HTTPS URL into the MCP server URL field. Choose OAuth with automatic client registration, review the permissions and create the connection.",
        code: serverUrl,
      },
    ],
  },
  claude: {
    name: "Claude",
    method: "Add a custom connector",
    requirement:
      "Use Claude on the web or in the app. If your organization manages connectors, its owner may need to add List to Ladle first.",
    docs: "https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp",
    steps: [
      {
        title: "Open Connectors in Claude",
        body: "Open Settings → Connectors and choose Add custom connector. Name it List to Ladle.",
      },
      {
        title: "Enter the remote MCP URL",
        body: "Paste this URL and choose OAuth. If prompted for a registration method, choose Automatic registration (DCR). Save the connector and select Connect.",
        code: serverUrl,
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
  "Use List to Ladle to list my meal planning weeks. Tell me which household is active. Tell me whether create_recipe is available. Don’t change anything.";

export function setupSteps(client: Client): Step[] {
  return [
    ...clients[client].steps,
    {
      title: "Approve your household",
      body: "Sign in on listtoladle.com. Check that the assistant and household shown are correct, then choose Allow full access to make changes or Allow read access only to view plans. Existing connections stay read-only until you disconnect and reconnect with full access. If you see the wrong household, cancel and switch households in List to Ladle before reconnecting.",
    },
    {
      title: "Try it in a new chat",
      body: "Refresh the available tools, enable List to Ladle in a new chat and send this prompt. If the session expires or you switch households, reconnect to approve access again.",
      code: testPrompt,
    },
  ];
}

export function agentGuide(client: Client) {
  const { name, method, requirement, docs } = clients[client];
  return [
    `# Connect List to Ladle to ${name} with ${method}`,
    "Help me connect the hosted List to Ladle MCP server. Use the HTTPS endpoint below. If you cannot change connector settings, guide me through them. Pause for me to sign in and approve access. Confirm destructive changes with me first. Leave passwords, payment details and final account deletion to me in the app. Never ask me to share credentials or session cookies.",
    requirement,
    ...setupSteps(client).map(({ title, body, code }, i) =>
      [`## ${i + 1}. ${title}`, body, code && ["```", code, "```"].join("\n")].filter(Boolean).join("\n\n"),
    ),
    `Official setup guide — ${docs}`,
  ].join("\n\n");
}
