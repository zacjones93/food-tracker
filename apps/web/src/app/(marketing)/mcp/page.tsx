import type { Metadata } from "next";
import Link from "next/link";
import { ArrowUpRight, LockKeyhole } from "lucide-react";
import { agentGuide, clients, selectClient, setupSteps, serverUrl } from "./guide";
import { CopyButton } from "./copy-button";

export const metadata: Metadata = {
  title: "Connect ChatGPT or Claude",
  description: "Connect ChatGPT or Claude to List to Ladle with full or read-only access.",
};

export default async function McpGuide({ searchParams }: { searchParams: Promise<{ client?: string }> }) {
  const client = selectClient((await searchParams).client);
  const guide = clients[client];
  return (
    <article className="mx-auto max-w-5xl px-5 py-12 sm:px-10 md:py-20">
      <p className="mb-4 text-xs font-bold uppercase tracking-[.2em] text-muted-foreground">
        Kitchen guide / MCP
      </p>
      <h1 className="font-heading text-4xl leading-tight text-foreground sm:text-6xl">
        Connect your kitchen
      </h1>
      <p className="mt-4 max-w-xl text-lg leading-relaxed text-muted-foreground">
        Ask what’s for dinner, find a recipe or check your grocery list from a chat. Choose where you want to
        use List to Ladle.
      </p>
      <div className="mt-6 flex flex-wrap items-center justify-between gap-3 rounded-xl border bg-muted/50 p-4">
        <div className="min-w-0">
          <p className="mb-1 text-sm font-semibold">Hosted MCP server URL</p>
          <code className="break-all text-sm sm:text-base">{serverUrl}</code>
        </div>
        <CopyButton text={serverUrl} label="Copy URL" />
      </div>
      <nav aria-label="Choose your assistant" className="mt-8 flex gap-6 border-b sm:gap-10">
        {(["chatgpt", "claude"] as const).map((key) => (
          <Link
            key={key}
            href={key === "claude" ? "/mcp?client=claude" : "/mcp"}
            scroll={false}
            aria-current={key === client ? "page" : undefined}
            className="border-b-[3px] border-transparent pb-3 font-semibold text-muted-foreground hover:text-foreground aria-[current=page]:border-primary aria-[current=page]:text-foreground"
          >
            {clients[key].name}
          </Link>
        ))}
      </nav>
      <div className="mt-8 grid items-start gap-10 md:grid-cols-[minmax(0,1fr)_17rem]">
        <aside className="rounded-xl bg-muted p-6 md:sticky md:top-8 md:col-start-2 md:row-start-1">
          <h2 className="font-heading text-2xl">Setting up with an agent?</h2>
          <p className="my-4 text-sm leading-relaxed">
            Share the {guide.name} steps with your assistant. You’ll sign in and approve access on List to
            Ladle.
          </p>
          <CopyButton key={client} label="Copy agent instructions" text={agentGuide(client)} />
          <a
            href={`/mcp/guide.md?client=${client}`}
            className="mt-4 flex items-center gap-1 text-sm underline underline-offset-4"
          >
            View Markdown <ArrowUpRight size={15} />
          </a>
          <div className="mt-6 border-t pt-5 text-sm leading-relaxed">
            <LockKeyhole className="mb-2" size={18} aria-hidden />
            <strong>Choose your access</strong>
            <p className="mt-1">
              Full access lets the assistant edit and delete plans, recipes and groceries, manage household
              members and settings, and use your account tools and AI budget. Read access only lets it view
              planning data. Sign out of the approving session to stop access.
            </p>
          </div>
        </aside>
        <section key={client} className="min-w-0 md:col-start-1 md:row-start-1">
          <h2 className="font-heading text-3xl">{guide.method}</h2>
          <p className="my-3 leading-relaxed">{guide.requirement}</p>
          <a
            href={guide.docs}
            className="inline-flex items-center gap-1 text-sm font-semibold underline underline-offset-4"
          >
            {guide.name} setup reference <ArrowUpRight size={15} />
          </a>
          <ol className="mt-7 divide-y border-t">
            {setupSteps(client).map(({ title, body, code }, index) => (
              <li key={title} className="py-6">
                <h3 className="flex items-baseline gap-3 text-lg font-bold">
                  <span className="font-heading text-xl text-muted-foreground">0{index + 1}</span>
                  {title}
                </h3>
                <p className="mt-2 break-words leading-relaxed text-muted-foreground">{body}</p>
                {code && (
                  <div className="mt-4 rounded-lg border bg-muted/50 p-3">
                    <pre className="overflow-x-auto pb-3 text-sm leading-relaxed">
                      <code>{code}</code>
                    </pre>
                    <CopyButton text={code} />
                  </div>
                )}
              </li>
            ))}
          </ol>
        </section>
      </div>
    </article>
  );
}
