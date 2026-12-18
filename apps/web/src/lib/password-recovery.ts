import "server-only";

import { getDB } from "@/db";
import { userTable } from "@/db/schema";
import { PASSWORD_RESET_TOKEN_EXPIRATION_SECONDS } from "@/constants";
import { getResetTokenKey } from "@/utils/auth-utils";
import { generateSessionToken } from "@/utils/auth";
import { sendPasswordResetEmail } from "@/utils/email";
import { getAllSessionIdsOfUser, getKV } from "@/utils/kv-session";
import { hashPassword, verifyPassword } from "@/utils/password-hasher";
import { eq, sql } from "drizzle-orm";

interface ResetTokenRecord {
  userId: string;
  passwordHash: string;
}

export class PasswordRecoveryError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "PasswordRecoveryError";
  }
}

async function requireKV() {
  const kv = await getKV();
  if (!kv) throw new Error("Can't connect to KV store");
  return kv;
}

/** Deletes every session of the user except `exceptSessionId`. */
export async function revokeUserSessions({
  userId,
  exceptSessionId,
}: {
  userId: string;
  exceptSessionId?: string;
}) {
  const kv = await requireKV();
  const sessions = await getAllSessionIdsOfUser(userId);
  await Promise.all(
    sessions
      .filter(({ key }) => key.split(":")[2] !== exceptSessionId)
      .map(({ key }) => kv.delete(key)),
  );
}

/** Always resolves without revealing whether the email belongs to an account. */
export async function requestPasswordReset({ email }: { email: string }) {
  const user = await getDB().query.userTable.findFirst({
    columns: { id: true, firstName: true, email: true, passwordHash: true },
    where: sql`lower(${userTable.email}) = ${email.toLowerCase()}`,
  });
  if (!user?.email || !user.passwordHash) return;

  const token = generateSessionToken();
  const record: ResetTokenRecord = { userId: user.id, passwordHash: user.passwordHash };
  await (await requireKV()).put(getResetTokenKey(token), JSON.stringify(record), {
    expirationTtl: PASSWORD_RESET_TOKEN_EXPIRATION_SECONDS,
  });
  await sendPasswordResetEmail({
    email: user.email,
    resetToken: token,
    username: user.firstName ?? user.email,
  });
}

async function replacePassword({
  userId,
  previousHash,
  password,
}: {
  userId: string;
  previousHash: string;
  password: string;
}) {
  const passwordHash = await hashPassword({ password });
  // The hash predicate makes a reset or change single-use when two requests race.
  const updated = await getDB()
    .update(userTable)
    .set({ passwordHash })
    .where(sql`${userTable.id} = ${userId} AND ${userTable.passwordHash} = ${previousHash}`)
    .returning({ id: userTable.id });
  if (!updated.length) throw new PasswordRecoveryError("This password was already changed. Try again.");
}

export async function resetPasswordWithToken({
  token,
  password,
}: {
  token: string;
  password: string;
}) {
  const kv = await requireKV();
  const key = getResetTokenKey(token);
  const record = await kv.get<ResetTokenRecord>(key, "json");
  if (!record) throw new PasswordRecoveryError("This reset link is invalid or has expired.");

  const user = await getDB().query.userTable.findFirst({
    columns: { passwordHash: true },
    where: eq(userTable.id, record.userId),
  });
  // A link issued before the latest password change is no longer valid.
  if (!user?.passwordHash || user.passwordHash !== record.passwordHash) {
    await kv.delete(key);
    throw new PasswordRecoveryError("This reset link is invalid or has expired.");
  }

  await replacePassword({ userId: record.userId, previousHash: user.passwordHash, password });
  await kv.delete(key);
  await revokeUserSessions({ userId: record.userId });
}

export async function changePassword({
  userId,
  currentSessionId,
  currentPassword,
  password,
}: {
  userId: string;
  currentSessionId: string;
  currentPassword: string;
  password: string;
}) {
  const user = await getDB().query.userTable.findFirst({
    columns: { passwordHash: true },
    where: eq(userTable.id, userId),
  });
  const isValid = user?.passwordHash
    ? await verifyPassword({ storedHash: user.passwordHash, passwordAttempt: currentPassword })
    : false;
  if (!user?.passwordHash || !isValid) throw new PasswordRecoveryError("The current password is incorrect.");

  await replacePassword({ userId, previousHash: user.passwordHash, password });
  await revokeUserSessions({ userId, exceptSessionId: currentSessionId });
}
