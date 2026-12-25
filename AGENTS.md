# Cloudflare Workers Next.js SaaS Template - AI Assistant Guidelines

This document provides comprehensive context and guidelines for AI assistants working on this project.

## Mobile development

Use Rust and Rune in `apps/rune` for all mobile work. Keep app code, menus, assets, and device builds in this client. Swift is limited to the WidgetKit extension and the refresh and timer bridges under `apps/rune/ios/Widget`. Keep dinner selection and sync in Rust. Do not add a second iOS application or a separate Xcode app target. For a device install, use `apps/rune/ios-device.sh` and verify that the installed executable is `Ladle.app/list-to-ladle`.

## Project Overview

This is a comprehensive, production-ready Next.js SaaS template designed to run on Cloudflare Workers with OpenNext. It includes authentication, team management, billing, and other common SaaS features needed to launch a modern web application.

**Live Demo**: [nextjs-saas-template.lubomirgeorgiev.com](https://nextjs-saas-template.lubomirgeorgiev.com/sign-up)

**GitHub Repository**: [cloudflare-workers-nextjs-saas-template](https://github.com/LubomirGeorgiev/cloudflare-workers-nextjs-saas-template)

## Key Capabilities

- **Authentication & Security**: Complete auth system with Lucia Auth, WebAuthn/Passkeys, OAuth, rate limiting, and session management
- **Multi-tenancy**: Teams/organizations with role-based permissions and tenant isolation
- **Billing System**: Credit-based billing with Stripe integration, usage tracking, and transaction history
- **Admin Dashboard**: User management, credit administration, and analytics
- **Modern Stack**: Next.js 15, React Server Components, TypeScript, Tailwind CSS, Shadcn UI
- **Edge Computing**: Cloudflare Workers with D1 database, KV storage, and global deployment
- **Email System**: React Email templates with Resend/Brevo integration
- **Developer Experience**: Full TypeScript support, Drizzle ORM, automated deployments

You are an expert in TypeScript, Node.js, Next.js App Router, React, Shadcn UI, Radix UI, Tailwind CSS and DrizzleORM.

## Tech Stack

### Frontend
- Next.js 15 (App Router)
- React Server Components
- TypeScript
- Tailwind CSS
- Shadcn UI (Built on Radix UI)
- Lucide Icons
- NUQS for URL state management
- Zustand for client state

### Backend (Cloudflare Workers with OpenNext)
- DrizzleORM
- Cloudflare D1 (SQLite Database)
- Cloudflare KV (Session/Cache Storage)
- Cloudflare R2 (File Storage)
- OpenNext for SSR/Edge deployment

### Authentication & Authorization
- Lucia Auth (User Management)
- KV-based session management
- CUID2 for ID generation
- Team-based multi-tenancy

## Project Structure

```
├── src/                          # Source directory
│   ├── actions/                  # Server actions
│   │   ├── credits.action.ts
│   │   ├── sign-out.action.ts
│   │   ├── team-actions.ts
│   │   ├── team-membership-actions.ts
│   │   └── team-role-actions.ts
│   ├── app/                      # Next.js App Router
│   │   ├── (admin)/              # Admin routes
│   │   │   └── admin/
│   │   │       ├── _actions/     # Admin-specific actions
│   │   │       ├── _components/  # Admin-specific components
│   │   │       └── users/        # User management
│   │   ├── (auth)/               # Auth-related routes
│   │   │   ├── _components/      # Auth components (SSO buttons, etc.)
│   │   │   ├── sign-in/          # Sign in functionality
│   │   │   ├── sign-up/          # Sign up functionality
│   │   │   ├── forgot-password/  # Password reset request
│   │   │   ├── reset-password/   # Password reset completion
│   │   │   ├── passkey/          # Passkey/WebAuthn authentication
│   │   │   ├── sso/              # SSO authentication
│   │   │   │   └── google/       # Google OAuth
│   │   │   ├── team-invite/      # Team invitation acceptance
│   │   │   └── verify-email/     # Email verification
│   │   ├── (dashboard)/          # Dashboard and app features
│   │   │   ├── dashboard/        # Main dashboard
│   │   │   └── layout.tsx
│   │   ├── (legal)/              # Legal pages (terms, privacy)
│   │   ├── (marketing)/          # Landing pages and marketing
│   │   ├── (settings)/           # User settings pages
│   │   │   └── settings/
│   │   │       ├── profile/      # Profile settings
│   │   │       └── sessions/     # Session management
│   │   ├── teams/                # Team management
│   │   │   ├── [teamSlug]/       # Team-specific routes (dynamic)
│   │   │   │   ├── members/      # Team member management
│   │   │   │   ├── settings/     # Team settings
│   │   │   │   └── billing/      # Team billing
│   │   │   └── create/           # Team creation
│   │   ├── dashboard/            # Additional dashboard routes
│   │   │   └── billing/          # User billing
│   │   ├── api/                  # API routes
│   │   │   ├── auth/             # Auth API endpoints
│   │   │   └── get-session/      # Session retrieval
│   │   └── globals.css           # Global styles
│   ├── components/               # React components
│   │   ├── landing/              # Landing page components
│   │   ├── teams/                # Team-related components
│   │   └── ui/                   # Shadcn UI components
│   ├── db/                       # Database related code
│   │   ├── migrations/           # Database migrations
│   │   └── schema.ts             # DrizzleORM schema
│   ├── hooks/                    # Custom React hooks
│   │   ├── useMediaQuery.ts
│   │   └── useSignOut.ts
│   ├── icons/                    # Custom icon components
│   ├── layouts/                  # Layout components
│   ├── lib/                      # Library utilities
│   │   ├── sso/                  # SSO integrations
│   │   ├── stripe.ts             # Stripe integration
│   │   ├── try-catch.ts          # Error handling utilities
│   │   └── utils.ts              # General utilities
│   ├── react-email/              # Email templates with react-email
│   │   ├── reset-password.tsx
│   │   ├── verify-email.tsx
│   │   └── team-invite.tsx
│   ├── schemas/                  # Zod validation schemas
│   ├── server/                   # Server-side utilities
│   │   ├── team-members.ts
│   │   ├── team-roles.ts
│   │   └── teams.ts
│   ├── state/                    # Client state management (Zustand)
│   │   ├── config.ts
│   │   ├── nav.ts
│   │   ├── session.ts
│   │   └── transaction.ts
│   ├── utils/                    # Core utilities
│   │   ├── auth.ts               # Authentication logic
│   │   ├── auth-utils.ts         # Auth helper utilities
│   │   ├── credits.ts            # Credit system utilities
│   │   ├── email.tsx             # Email sending utilities
│   │   ├── kv-session.ts         # Session handling with KV
│   │   ├── team-auth.ts          # Team authorization utilities
│   │   ├── rate-limit.ts         # Rate limiting
│   │   ├── webauthn.ts           # WebAuthn/Passkey utilities
│   │   └── with-kv-cache.ts      # KV caching utilities
│   ├── constants.ts              # Application constants
│   ├── flags.ts                  # Feature flags
│   └── types.ts                  # Type definitions
├── public/                       # Static assets
├── scripts/                      # Build and deployment scripts
└── .wrangler/                    # Cloudflare Workers config
```

## Development Status

### Completed Features
- Infrastructure setup (Next.js, Cloudflare Workers, D1, KV)
- Authentication system (Lucia Auth)
- User management and settings
- Session management with KV storage
- Dashboard layout with navigation
- Password reset flow
- Email system with templates
- Security enhancements (rate limiting, input sanitization)
- Credit-based billing system
- Stripe payment processing
- Multi-tenancy implementation
- Team management with roles and permissions
- Admin dashboard

### In Progress
- Real-time updates
- Analytics dashboard
- File upload system with R2
- Audit logging

### Key Features

#### User Management
- Authentication (Lucia Auth)
- User profiles and settings
- Session management
- Admin panel with user/credit/transaction management
- Team management with role-based permissions

#### Multi-Tenancy
- Teams and organizations
- Role-based access control (system and custom roles)
- Fine-grained permissions with JSON storage
- Team invitations and onboarding
- Team settings and management

#### Billing & Subscriptions
- Credit-based billing system
- Credit packages and pricing
- Credit usage tracking
- Transaction history
- Monthly credit refresh
- Stripe payment processing

## Code Style and Structure

### General Principles

- Write concise, technical TypeScript code with accurate examples.
- Use functional and declarative programming patterns; avoid classes.
- Prefer iteration and modularization over code duplication.
- Use descriptive variable names with auxiliary verbs (e.g., isLoading, hasError).
- Structure files: exported component, subcomponents, helpers, static content, types.
- Never delete any comments in the code unless they are no longer relevant.

### Function Guidelines

- When a function has more than 1 parameter, always pass them as a named object.
- Use the "function" keyword for pure functions.
- Avoid unnecessary curly braces in conditionals; use concise syntax for simple statements.

### Import Guidelines

- Add `import "server-only"` at the top of the file (ignore this rule for page.tsx files) if it's only intended to be used on the server.
- When creating React server actions always use `import { useServerAction } from "zsa-react"`

### Package Management

- Before adding any new packages, always check if we already have them in `package.json` to avoid duplicates.
- Use `pnpm` for all package management operations.
- Always use pnpm to install dependencies.

### Type Definitions

- When you have to add a global type, add it to `custom-env.d.ts` instead of `cloudflare-env.d.ts`, because otherwise it will be overridden by `pnpm run cf-typegen`.

## TypeScript Conventions

### Type Definitions

- Use TypeScript for all code; prefer interfaces over types.
- Avoid enums; use maps instead.
- Use functional components with TypeScript interfaces.

### Naming Conventions

- Use lowercase with dashes for directories (e.g., components/auth-wizard).
- Favor named exports for components.

### Syntax and Formatting

- Use declarative JSX.
- Avoid unnecessary curly braces in conditionals; use concise syntax for simple statements.

## UI and Styling

### Component Libraries

- Use Shadcn UI, Hero-UI, and Tailwind for components and styling.
- Implement responsive design with Tailwind CSS; use a mobile-first approach.
- Optimize for light and dark mode.

### Layout Guidelines

- When using a "container" class, use the "mx-auto" class to center the content.

### Performance Optimization

- Minimize 'use client', 'useEffect', and 'setState'; favor React Server Components (RSC).
- Wrap client components in Suspense with fallback.
- Use dynamic loading for non-critical components.
- Optimize images: use WebP format, include size data, implement lazy loading.

## Next.js Patterns

### Key Conventions

- Use 'nuqs' for URL search parameter state management.
- Optimize Web Vitals (LCP, CLS, FID).
- Follow Next.js docs for Data Fetching, Rendering, and Routing.

### Client Component Usage

Limit 'use client':
- Favor server components and Next.js SSR.
- Use only for Web API access in small components.
- Avoid for data fetching or state management.

### Performance Guidelines

- Minimize 'use client', 'useEffect', and 'setState'; favor React Server Components (RSC).
- Wrap client components in Suspense with fallback.
- Use dynamic loading for non-critical components.

## Authentication Guidelines

### Authentication Stack

The authentication logic is in `src/utils/auth.ts` and `src/utils/kv-session.ts` and is based on Lucia Auth.

### Server Components

If we want to access the session in a server component, we need to use the `getSessionFromCookie` function in `src/utils/auth.ts`.

### Client Components

If we want to access the session in a client component, we can get it from `const session = useSessionStore();` in `src/state/session.ts`.

**CRITICAL**: The session store returns the entire store state, NOT just the session object. To access user data:

```typescript
// ✅ CORRECT
const session = useSessionStore();
if (session.session?.user) {
  // Access user properties
  const userId = session.session.user.id;
}

// ❌ WRONG - will cause TypeScript errors
const session = useSessionStore();
if (session?.user) {  // Property 'user' does not exist
  // ...
}
```

**Session store structure:**
- `session.session` - The actual SessionValidationResult (contains user, activeTeamId, etc.)
- `session.isLoading` - Loading state boolean
- `session.lastFetched` - Last fetch timestamp

## Server Actions (ZSA)

This project uses `zsa` (Zod Server Actions) for type-safe server actions.

### ZSA Error Codes

**CRITICAL**: When throwing ZSA errors for authentication checks, always use the correct error code:

```typescript
// ✅ CORRECT
throw new ZSAError("NOT_AUTHORIZED", "You must be logged in");

// ❌ WRONG - will cause TypeScript build errors
throw new ZSAError("UNAUTHORIZED", "You must be logged in");
```

**Valid ZSA error codes:**
- `"NOT_AUTHORIZED"` - User not authenticated/logged in
- `"FORBIDDEN"` - User authenticated but lacks permission
- `"NOT_FOUND"` - Resource not found
- `"CONFLICT"` - Resource conflict (e.g., duplicate)
- `"PRECONDITION_FAILED"` - Precondition not met
- `"INPUT_PARSE_ERROR"` - Input validation failed
- `"OUTPUT_PARSE_ERROR"` - Output validation failed
- `"ERROR"` - Generic error
- `"TIMEOUT"` - Operation timed out
- `"INTERNAL_SERVER_ERROR"` - Server error

**Common patterns:**
```typescript
// Check authentication
const session = await getSessionFromCookie();
if (!session) {
  throw new ZSAError("NOT_AUTHORIZED", "You must be logged in");
}

// Check team membership/permissions
if (!session.activeTeamId) {
  throw new ZSAError("FORBIDDEN", "No active team selected");
}

await requirePermission(session.user.id, teamId, TEAM_PERMISSIONS.SOME_PERMISSION);
```

## Database Patterns

The database schema is in `src/db/schema.ts`.

### Drizzle ORM Guidelines

- Never use Drizzle ORM Transactions since Cloudflare D1 doesn't support them.
- When inserting or updating items with Drizzle ORM never pass an id since we autogenerate it in the schema.
- When using `db.insert().values()` never pass and id because we autogenerate them.

### Migration Workflow

Never generate SQL migration files. Instead after making changes to `./src/db/schema.ts` you should run `pnpm db:generate [MIGRATION_NAME]` to generate the migrations.

### Executing SQL Scripts and Commands

**Execute SQL files:**
```bash
wrangler d1 execute $(node scripts/get-db-name.mjs) --local --file <path/to/file.sql>
wrangler d1 execute $(node scripts/get-db-name.mjs) --remote --file <path/to/file.sql>
```

**Execute SQL commands directly:**
```bash
wrangler d1 execute $(node scripts/get-db-name.mjs) --local --command "SELECT * FROM user"
wrangler d1 execute $(node scripts/get-db-name.mjs) --remote --command "SELECT * FROM user"
```

**Important SQL Syntax Notes:**

1. **strftime with INSERT** - When using `strftime('%s', 'now')` in INSERT statements, use SELECT syntax to avoid column count errors:
   ```sql
   -- ❌ BAD: May cause "4 values for 3 columns" error
   INSERT INTO table (col1, col2, col3) VALUES ('val1', 'val2', strftime('%s', 'now'))

   -- ✅ GOOD: Use SELECT to ensure proper value handling
   INSERT INTO table (col1, col2, col3)
   SELECT 'val1', 'val2', strftime('%s', 'now')
   ```

2. **Batch Execution** - When executing SQL files with multiple statements, ensure each statement is properly terminated with semicolons.

3. **Database Name Helper** - Always use `$(node scripts/get-db-name.mjs)` to get the correct database name from wrangler.jsonc.

## Cloudflare Stack

You are also excellent at Cloudflare Workers and other tools like D1 serverless database and KV. You can suggest usage of new tools (changes in wrangler.jsonc file) to add more primitives like:
- R2: File storage
- KV: Key-value storage
  - Always use the existing KV namespace in `wrangler.jsonc` don't ever create new ones.
- AI: AI multimodal inference
- others primitives in `wrangler.jsonc`
- After adding a new primitive to `wrangler.jsonc`, always run `pnpm run cf-typegen` to generate the new types.

### Cloudflare Context Access

Cloudflare bindings accessed through getCloudflareContext

## State Management

- Server state with React Server Components
- Client state with Zustand where needed
- URL state with NUQS

## Security & Performance

- Edge computing with Cloudflare Workers
- React Server Components for performance
- Session-based auth with KV storage
- Rate limiting for API endpoints
- Input validation and sanitization
- Efficient data fetching and asset optimization

## Terminal Commands

In the terminal, you are also an expert at suggesting wrangler commands.

<!-- gitnexus:start -->
# GitNexus — Code Intelligence

This project is indexed by GitNexus as **food-tracker-main** (6320 symbols, 13619 relationships, 300 execution flows). Use the GitNexus MCP tools to understand code, assess impact, and navigate safely.

> Index stale? Run `node .gitnexus/run.cjs analyze` from the project root — it auto-selects an available runner. No `.gitnexus/run.cjs` yet? `npx gitnexus analyze` (npm 11 crash → `npm i -g gitnexus`; #1939).

## Always Do

- **MUST run impact analysis before editing any symbol.** Before modifying a function, class, or method, run `impact({target: "symbolName", direction: "upstream"})` and report the blast radius (direct callers, affected processes, risk level) to the user.
- **MUST run `detect_changes()` before committing** to verify your changes only affect expected symbols and execution flows. For regression review, compare against the default branch: `detect_changes({scope: "compare", base_ref: "main"})`.
- **MUST warn the user** if impact analysis returns HIGH or CRITICAL risk before proceeding with edits.
- When exploring unfamiliar code, use `query({search_query: "concept"})` to find execution flows instead of grepping. It returns process-grouped results ranked by relevance.
- When you need full context on a specific symbol — callers, callees, which execution flows it participates in — use `context({name: "symbolName"})`.
- For security review, `explain({target: "fileOrSymbol"})` lists taint findings (source→sink flows; needs `analyze --pdg`).

## Never Do

- NEVER edit a function, class, or method without first running `impact` on it.
- NEVER ignore HIGH or CRITICAL risk warnings from impact analysis.
- NEVER rename symbols with find-and-replace — use `rename` which understands the call graph.
- NEVER commit changes without running `detect_changes()` to check affected scope.

## Resources

| Resource | Use for |
|----------|---------|
| `gitnexus://repo/food-tracker-main/context` | Codebase overview, check index freshness |
| `gitnexus://repo/food-tracker-main/clusters` | All functional areas |
| `gitnexus://repo/food-tracker-main/processes` | All execution flows |
| `gitnexus://repo/food-tracker-main/process/{name}` | Step-by-step execution trace |

## CLI

| Task | Read this skill file |
|------|---------------------|
| Understand architecture / "How does X work?" | `.claude/skills/gitnexus/gitnexus-exploring/SKILL.md` |
| Blast radius / "What breaks if I change X?" | `.claude/skills/gitnexus/gitnexus-impact-analysis/SKILL.md` |
| Trace bugs / "Why is X failing?" | `.claude/skills/gitnexus/gitnexus-debugging/SKILL.md` |
| Rename / extract / split / refactor | `.claude/skills/gitnexus/gitnexus-refactoring/SKILL.md` |
| Tools, resources, schema reference | `.claude/skills/gitnexus/gitnexus-guide/SKILL.md` |
| Index, status, clean, wiki CLI commands | `.claude/skills/gitnexus/gitnexus-cli/SKILL.md` |

<!-- gitnexus:end -->
