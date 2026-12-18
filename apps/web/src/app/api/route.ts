import { getDB } from "@/db";
import { teamSettingsTable } from "@/db/schema";
import {
  assertMobileMutationOrigin,
  createMobileSessionDTO,
  MobileAPIError,
  mobileAPIErrorResponse,
  requireMobileSession,
} from "@/lib/mobile-auth";
import { getMobileWorkspace } from "@/lib/mobile-workspace";
import { eq } from "drizzle-orm";
import { z } from "zod";
import { POST as signIn } from "./mobile/auth/sign-in/route";
import { POST as signOut } from "./mobile/auth/sign-out/route";
import { POST as signUp } from "./mobile/auth/sign-up/route";
import { PATCH as switchTeam } from "./mobile/session/route";

// The Rune client signs in and loads its workspace through this single
// endpoint. Each action delegates to the matching /api/mobile route.
const actions = {
  login: { handler: signIn, path: "/api/mobile/auth/sign-in", method: "POST" },
  register: { handler: signUp, path: "/api/mobile/auth/sign-up", method: "POST" },
  logout: { handler: signOut, path: "/api/mobile/auth/sign-out", method: "POST" },
  switch: { handler: switchTeam, path: "/api/mobile/session", method: "PATCH" },
} as const;

const actionSchema = z.object({
  action: z.enum(Object.keys(actions) as [keyof typeof actions, ...(keyof typeof actions)[]]),
});

export async function GET() {
  try {
    const context = await requireMobileSession();
    const [session, workspace, settings] = await Promise.all([
      createMobileSessionDTO(context),
      getMobileWorkspace({ permissions: context.permissions, teamId: context.teamId }),
      getDB().query.teamSettingsTable.findFirst({
        columns: { aiEnabled: true },
        where: eq(teamSettingsTable.teamId, context.teamId),
      }),
    ]);

    return Response.json({
      ...workspace,
      aiEnabled: settings?.aiEnabled ?? false,
      activeTeam: session.activeTeam,
      teams: session.teams,
      user: session.user,
      permissions: session.permissions,
      entitlements: session.entitlements,
    }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}

export async function POST(request: Request) {
  try {
    assertMobileMutationOrigin(request);
    const body: unknown = await request.json().catch(() => {
      throw new MobileAPIError(400, "Invalid request");
    });
    const { action } = actionSchema.parse(body);
    const { handler, path, method } = actions[action];
    const headers = new Headers(request.headers);
    headers.delete("content-length");

    return await handler(new Request(new URL(path, request.url), {
      method,
      headers,
      body: JSON.stringify(body),
    }));
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}
