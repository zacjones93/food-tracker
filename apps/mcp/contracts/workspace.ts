import type { z } from "zod";
import type { getRuneWorkspace } from "../../web/src/lib/rune-workspace";
import type { createMobileSessionDTO } from "../../web/src/lib/mobile-auth";
import type { workspace } from "../src/server";

// Mirror JSON serialization without importing server-only code at runtime.
type Wire<T> = T extends Date ? string : T extends object ? { [K in keyof T]: Wire<T[K]> } : T;
type App = Awaited<ReturnType<typeof getRuneWorkspace>>;
type Session = Awaited<ReturnType<typeof createMobileSessionDTO>>;
type Snapshot = z.input<typeof workspace>;
type Assert<T extends true> = T;
type Compatible<T extends Snapshot> = T;
export type CompatibleSnapshot = Compatible<Wire<App & Pick<Session, "activeTeam">>>;
type Collections = { [K in keyof App]: App[K] extends readonly unknown[] ? K : never }[keyof App];
export type AllCollectionsHandled = Assert<Collections extends keyof Snapshot ? true : false>;
