import {
  AccountDeletionAuthenticationError,
  AccountDeletionBlockedError,
  deleteAccount,
  getAccountDeletionPreview,
} from "@/lib/account-deletion";
import {
  accountDeletionRequestSchema,
  getOwnershipTransferMessage,
} from "@/lib/account-deletion-contract";
import {
  assertMobileMutationOrigin,
  MobileAPIError,
  mobileAPIErrorResponse,
} from "@/lib/mobile-auth";
import { getDB } from "@/db";
import { userTable } from "@/db/schema";
import { userSettingsSchema } from "@/schemas/settings.schema";
import {
  deleteSessionTokenCookie,
  getSessionFromCookie,
} from "@/utils/auth";
import { updateAllSessionsOfUser } from "@/utils/kv-session";
import { RATE_LIMITS, withRateLimit } from "@/utils/with-rate-limit";
import { eq } from "drizzle-orm";

const noStoreHeaders = { "Cache-Control": "no-store" };

export async function GET() {
  try {
    const session = await getSessionFromCookie();
    if (!session) throw new MobileAPIError(401, "Authentication required");

    const preview = await getAccountDeletionPreview({ userId: session.user.id });
    return Response.json(preview, { headers: noStoreHeaders });
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}

const profileSchema = userSettingsSchema.extend({
  firstName: userSettingsSchema.shape.firstName.trim().max(255),
  lastName: userSettingsSchema.shape.lastName.trim().max(255),
});

export async function PATCH(request: Request) {
  try {
    assertMobileMutationOrigin(request);
    const session = await getSessionFromCookie();
    if (!session) throw new MobileAPIError(401, "Authentication required");
    const input = profileSchema.parse(await request.json());

    await withRateLimit(async () => {
      await getDB()
        .update(userTable)
        .set({ firstName: input.firstName, lastName: input.lastName })
        .where(eq(userTable.id, session.user.id));
      await updateAllSessionsOfUser(session.user.id);
    }, { ...RATE_LIMITS.SETTINGS, userIdentifier: session.user.id });

    return Response.json({ success: true }, { headers: noStoreHeaders });
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}

export async function DELETE(request: Request) {
  try {
    assertMobileMutationOrigin(request);
    const session = await getSessionFromCookie();
    if (!session) throw new MobileAPIError(401, "Authentication required");
    const input = accountDeletionRequestSchema.parse(await request.json());

    const result = await withRateLimit(
      () => deleteAccount({ input, userId: session.user.id }),
      { ...RATE_LIMITS.ACCOUNT_DELETION, userIdentifier: session.user.id },
    );
    await deleteSessionTokenCookie();

    return Response.json(result, { headers: noStoreHeaders });
  } catch (error) {
    if (error instanceof AccountDeletionAuthenticationError) {
      return mobileAPIErrorResponse(new MobileAPIError(403, error.message));
    }
    if (error instanceof AccountDeletionBlockedError) {
      return mobileAPIErrorResponse(
        new MobileAPIError(409, getOwnershipTransferMessage(error.preview)),
      );
    }
    return mobileAPIErrorResponse(error);
  }
}
