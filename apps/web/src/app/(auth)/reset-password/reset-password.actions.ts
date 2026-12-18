"use server";

import { createServerAction, ZSAError } from "zsa";
import { z } from "zod";
import { PasswordRecoveryError, resetPasswordWithToken } from "@/lib/password-recovery";
import { RATE_LIMITS, withRateLimit } from "@/utils/with-rate-limit";

export const resetPasswordAction = createServerAction()
  .input(z.object({
    token: z.string().min(1).max(128),
    password: z.string().min(8, "Password must be at least 8 characters").max(255),
  }))
  .handler(async ({ input }) =>
    withRateLimit(async () => {
      try {
        await resetPasswordWithToken(input);
        return { success: true };
      } catch (error) {
        if (error instanceof PasswordRecoveryError) throw new ZSAError("PRECONDITION_FAILED", error.message);
        throw error;
      }
    }, RATE_LIMITS.RESET_PASSWORD),
  );
