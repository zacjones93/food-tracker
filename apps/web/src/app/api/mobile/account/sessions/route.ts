import { revokeUserSessions } from "@/lib/password-recovery";
import {
  assertMobileMutationOrigin,
  MobileAPIError,
  mobileAPIErrorResponse,
} from "@/lib/mobile-auth";
import { getSessionFromCookie } from "@/utils/auth";
import { deleteKVSession, getAllSessionIdsOfUser, getKVSession } from "@/utils/kv-session";
import { RATE_LIMITS, withRateLimit } from "@/utils/with-rate-limit";
import { z } from "zod";

const noStoreHeaders = { "Cache-Control": "no-store" };

async function requireSession() {
  const session = await getSessionFromCookie();
  if (!session) throw new MobileAPIError(401, "Authentication required");
  return session;
}

export async function GET() {
  try {
    const session = await requireSession();
    const keys = await getAllSessionIdsOfUser(session.user.id);
    const sessions = await Promise.all(
      keys.map(({ key }) => getKVSession(key.split(":")[2], session.user.id)),
    );

    return Response.json({
      sessions: sessions
        .filter((stored) => stored !== null)
        .sort((a, b) => b.createdAt - a.createdAt)
        .map(({ id, createdAt, expiresAt, userAgent, ip, country, city, authenticationType }) => ({
          id,
          createdAt,
          expiresAt,
          userAgent,
          ip,
          country,
          city,
          authenticationType,
          current: id === session.id,
        })),
    }, { headers: noStoreHeaders });
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}

export async function DELETE(request: Request) {
  try {
    assertMobileMutationOrigin(request);
    const session = await requireSession();
    const { id } = z.object({ id: z.string().min(1).max(128) }).parse(await request.json());
    if (id === session.id) throw new MobileAPIError(403, "Use sign out to end the current session");

    await withRateLimit(
      () => id === "others"
        ? revokeUserSessions({ userId: session.user.id, exceptSessionId: session.id })
        : deleteKVSession(id, session.user.id),
      { ...RATE_LIMITS.DELETE_SESSION, userIdentifier: session.user.id },
    );
    return Response.json({ success: true }, { headers: noStoreHeaders });
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}
