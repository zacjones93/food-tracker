import { requestPasswordReset } from "@/lib/password-recovery";
import { assertMobileMutationOrigin, mobileAPIErrorResponse } from "@/lib/mobile-auth";
import { RATE_LIMITS, withRateLimit } from "@/utils/with-rate-limit";
import { z } from "zod";

const forgotPasswordSchema = z.object({
  email: z.string().trim().toLowerCase().email(),
});

export async function POST(request: Request) {
  try {
    assertMobileMutationOrigin(request);
    const { email } = forgotPasswordSchema.parse(await request.json());
    await withRateLimit(() => requestPasswordReset({ email }), RATE_LIMITS.FORGOT_PASSWORD);
    return Response.json({ success: true }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    return mobileAPIErrorResponse(error);
  }
}
