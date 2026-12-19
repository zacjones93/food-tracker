import "server-only";

import { and, eq, gt, isNull } from "drizzle-orm";
import { z } from "zod";
import * as teams from "@/actions/team-management.actions";
import * as invites from "@/actions/team-invites.actions";
import * as settings from "@/actions/team-settings.actions";
import { disconnectDialAction } from "@/app/(settings)/settings/integrations/integrations.actions";
import { approveDialConnectionAction } from "@/app/(dashboard)/integrations/dial/connect/connect.actions";
import { getDB } from "@/db";
import { TEAM_PERMISSIONS, teamMembershipTable, teamInvitationTable, teamSettingsTable } from "@/db/schema";
import { getDialConnectionIntent, getDialConnectionStatus } from "@/lib/dial-integration";
import { assertMobileMutationOrigin, MobileAPIError, mobileAPIErrorResponse, requireMobileSession } from "@/lib/mobile-auth";

export async function GET() {
  try {
    const { session, teamId, userId, activeTeam, permissions } = await requireMobileSession();
    const db = getDB();
    const pending = and(isNull(teamInvitationTable.acceptedAt), gt(teamInvitationTable.expiresAt, new Date()));
    const [members, received, sent, preferences, dial] = await Promise.all([
      db.query.teamMembershipTable.findMany({
        where: and(eq(teamMembershipTable.teamId, teamId), eq(teamMembershipTable.isActive, 1)),
        columns: { id: true, userId: true, roleId: true },
        with: { user: { columns: { email: true, firstName: true, lastName: true } } },
      }),
      db.query.teamInvitationTable.findMany({
        where: and(eq(teamInvitationTable.email, session.user.email), pending),
        columns: { id: true, roleId: true },
        with: { team: { columns: { name: true } } },
      }),
      permissions.includes(TEAM_PERMISSIONS.INVITE_MEMBERS) ? db.query.teamInvitationTable.findMany({
        where: and(eq(teamInvitationTable.teamId, teamId), pending),
        columns: { id: true, email: true, roleId: true },
      }) : [],
      permissions.includes(TEAM_PERMISSIONS.EDIT_TEAM_SETTINGS) ? db.query.teamSettingsTable.findFirst({
        where: eq(teamSettingsTable.teamId, teamId),
        columns: { recipeVisibilityMode: true, defaultRecipeVisibility: true, autoAddIngredientsToGrocery: true,
          aiEnabled: true, aiMonthlyBudgetUsd: true, aiMaxTokensPerRequest: true, aiMaxRequestsPerDay: true },
      }) : null,
      getDialConnectionStatus({ teamId, userId }),
    ]);
    return Response.json({
      teamId, name: activeTeam.name, description: activeTeam.description,
      isDefault: session.user.defaultTeamId === teamId, permissions,
      members, received, sent, preferences: preferences ?? null, dial,
    }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}

const role = z.enum(["admin", "member", "guest"]);
const id = z.string().min(1).max(255);
const name = z.string().trim().min(2).max(255);
const description = z.string().trim().max(1000);
const intent = z.string().min(32).max(500);
const command = z.discriminatedUnion("action", [
  z.object({ action: z.literal("create"), name, description, slug: z.string().min(2).max(255).regex(/^[a-z0-9]+(-[a-z0-9]+)*$/) }),
  z.object({ action: z.literal("edit"), name, description }),
  z.object({ action: z.literal("default") }),
  z.object({ action: z.literal("invite"), email: z.string().trim().email().toLowerCase(), roleId: role }),
  z.object({ action: z.literal("cancel"), inviteId: id }),
  z.object({ action: z.literal("accept"), inviteId: id }),
  z.object({ action: z.literal("decline"), inviteId: id }),
  z.object({ action: z.literal("role"), membershipId: id, roleId: role.or(z.literal("owner")) }),
  z.object({ action: z.literal("remove"), membershipId: id }),
  z.object({ action: z.literal("catalog"), recipeVisibilityMode: z.enum(["all", "team_only"]) }),
  z.object({ action: z.literal("sharing"), defaultRecipeVisibility: z.enum(["private", "unlisted", "public"]) }),
  z.object({ action: z.literal("ingredients"), autoAddIngredientsToGrocery: z.boolean() }),
  z.object({ action: z.literal("assistant"), aiEnabled: z.boolean(), aiMonthlyBudgetUsd: z.string().regex(/^\d{1,8}(\.\d{1,4})?$/),
    aiMaxTokensPerRequest: z.number().int().positive().max(2147483647), aiMaxRequestsPerDay: z.number().int().positive().max(2147483647) }),
  z.object({ action: z.literal("disconnect"), layer: z.enum(["account","team"]) }),
  z.object({ action: z.literal("review"), intent }),
  z.object({ action: z.literal("approve"), intent }),
]);

// Keep the web actions responsible for permissions and side effects. Never
// serialize their raw return values, which may include an invitation token.
async function execute({ input, teamId, owner }: { input: z.infer<typeof command>; teamId: string; owner: boolean }) {
  switch (input.action) {
    case "create": return teams.createTeamAction(input);
    case "edit": return teams.updateTeamAction({ ...input, teamId });
    case "default": return teams.setDefaultTeamAction({ teamId });
    case "invite": return invites.createTeamInviteAction({ ...input, teamId, isSystemRole: true });
    case "accept": return invites.acceptTeamInviteByIdAction(input);
    case "decline": return invites.declineTeamInviteAction(input);
    case "cancel": {
      const invite = await getDB().query.teamInvitationTable.findFirst({
        where: and(eq(teamInvitationTable.id, input.inviteId), eq(teamInvitationTable.teamId, teamId), isNull(teamInvitationTable.acceptedAt)),
        columns: { id: true },
      });
      if (!invite) throw new MobileAPIError(404, "Invitation unavailable");
      return invites.cancelTeamInviteAction(input);
    }
    case "role":
    case "remove": {
      const member = await getDB().query.teamMembershipTable.findFirst({
        where: and(eq(teamMembershipTable.id, input.membershipId), eq(teamMembershipTable.teamId, teamId)),
        columns: { roleId: true },
      });
      if (!member || member.roleId === "owner" || (input.action === "role" && input.roleId === "owner" && !owner))
        throw new MobileAPIError(403, "Cannot change this membership");
      return input.action === "remove" ? teams.removeTeamMemberAction({ ...input, teamId })
        : teams.changeMemberRoleAction({ ...input, teamId, isSystemRole: true });
    }
    case "catalog": return settings.updateRecipeVisibilityModeAction({ ...input, teamId });
    case "sharing": return settings.updateDefaultRecipeVisibilityAction({ ...input, teamId });
    case "ingredients": return settings.updateAutoAddIngredientsAction({ ...input, teamId });
    case "assistant": return settings.updateAiSettingsAction({ ...input, teamId });
    case "disconnect": return disconnectDialAction(input);
    case "approve": return approveDialConnectionAction(input);
    case "review": throw new MobileAPIError(400, "Review required");
  }
}

export async function POST(request: Request) {
  try {
    assertMobileMutationOrigin(request);
    const { teamId, memberships } = await requireMobileSession();
    const body = await request.json().catch(() => null);
    const { expectedTeamId } = z.object({ expectedTeamId: id }).parse(body);
    if (expectedTeamId !== teamId) throw new MobileAPIError(409, "Active household changed. Refresh before continuing.");
    const input = command.parse(body);
    if (input.action === "review") {
      const request = await getDialConnectionIntent(input.intent);
      if (!request || request.status !== "pending" || request.expiresAt <= new Date())
        throw new MobileAPIError(404, "Start a new connection from Dial Your Espresso.");
      return Response.json({ scopes: request.requestedScopes, account: request.dialUserLabel, team: request.dialTeamLabel });
    }
    const owner = memberships.some(m => m.id === teamId && m.roleId === "owner");
    const [result, error] = await execute({ input, teamId, owner });
    if (error) {
      if (error.code === "FORBIDDEN" || error.message.startsWith("FORBIDDEN")) throw new MobileAPIError(403, "You cannot make this change.");
      if (error.code === "CONFLICT") throw new MobileAPIError(409, error.message);
      throw new MobileAPIError(400, "Could not save this change. Check your inputs and permissions.");
    }
    return Response.json({ success: true, returnUrl: result && "returnUrl" in result ? result.returnUrl : undefined });
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}
