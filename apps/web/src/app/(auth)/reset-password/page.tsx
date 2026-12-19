import type { Metadata } from "next";
import { ResetPasswordForm } from "./reset-password.client";

export const metadata: Metadata = {
  title: "Reset Password",
  referrer: "no-referrer",
};

export default async function ResetPasswordPage({
  searchParams,
}: {
  searchParams: Promise<{ token?: string }>;
}) {
  const { token } = await searchParams;

  return (
    <div className="my-6 flex min-h-[90vh] flex-col items-center justify-center bg-background px-4 md:my-10">
      <div className="w-full max-w-md space-y-6 rounded-xl border border-border bg-card p-6 shadow-lg md:p-10">
        <h1 className="text-center text-2xl font-bold tracking-tight text-foreground md:text-3xl">
          Choose a new password
        </h1>
        {token ? (
          <ResetPasswordForm token={token} />
        ) : (
          <p className="text-center text-muted-foreground">
            This link is incomplete. Request a new one from the app.
          </p>
        )}
      </div>
    </div>
  );
}
