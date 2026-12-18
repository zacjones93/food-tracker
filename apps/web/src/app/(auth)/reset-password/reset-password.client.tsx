"use client";

import { useState, type FormEvent } from "react";
import Link from "next/link";
import { useServerAction } from "zsa-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { resetPasswordAction } from "./reset-password.actions";

export function ResetPasswordForm({ token }: { token: string }) {
  const reset = useServerAction(resetPasswordAction);
  const [message, setMessage] = useState("");

  if (reset.isSuccess) {
    return (
      <p role="status" className="text-center text-muted-foreground">
        Password updated.{" "}
        <Link href="/sign-in" className="font-medium text-primary underline">
          Sign in with your new password
        </Link>
      </p>
    );
  }

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const password = String(data.get("password"));
    if (password !== data.get("confirm")) return setMessage("The passwords do not match.");
    const [, error] = await reset.execute({ token, password });
    setMessage(error?.message ?? "");
  }

  return (
    <form onSubmit={onSubmit} className="space-y-4">
      <div className="space-y-2">
        <Label htmlFor="new-password">New password</Label>
        <Input id="new-password" type="password" name="password" minLength={8} required autoComplete="new-password" />
      </div>
      <div className="space-y-2">
        <Label htmlFor="confirm-password">Confirm new password</Label>
        <Input id="confirm-password" type="password" name="confirm" minLength={8} required autoComplete="new-password" />
      </div>
      {message && <p role="alert" className="text-sm text-destructive">{message}</p>}
      <Button type="submit" className="w-full" disabled={reset.isPending}>
        {reset.isPending ? "Updating…" : "Update password"}
      </Button>
    </form>
  );
}
