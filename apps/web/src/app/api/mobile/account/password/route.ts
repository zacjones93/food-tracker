import { changePassword, PasswordRecoveryError } from "@/lib/password-recovery";
import {
  assertMobileMutationOrigin,
  MobileAPIError,
  mobileAPIErrorResponse,
} from "@/lib/mobile-auth";
import { getSessionFromCookie } from "@/utils/auth";
import { RATE_LIMITS, withRateLimit } from "@/utils/with-rate-limit";
import { z } from "zod";

const changePasswordSchema = z.object({
  currentPassword: z.string().min(1).max(255),
  password: z.string().min(8).max(255),
});

export async function POST(request: Request) {
  try {
    assertMobileMutationOrigin(request);
    const session = await getSessionFromCookie();
    if (!session) throw new MobileAPIError(401, "Authentication required");
    const input = changePasswordSchema.parse(await request.json());

    await withRateLimit(
      () => changePassword({
        userId: session.user.id,
        currentSessionId: session.id,
        currentPassword: input.currentPassword,
        password: input.password,
      }),
      { ...RATE_LIMITS.RESET_PASSWORD, userIdentifier: session.user.id },
    );
    return Response.json({ success: true }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    if (error instanceof PasswordRecoveryError) {
      return mobileAPIErrorResponse(new MobileAPIError(403, error.message));
    }
    return mobileAPIErrorResponse(error);
  }
}
