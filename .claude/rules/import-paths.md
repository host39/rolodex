---
paths:
  - "**/*.{ts,tsx,js,mjs}"
---

# Import Paths (TypeScript)

Never use `./` or `../` in imports or re-exports. Biome enforces this.

The web app imports its own files as `@web/<path-from-src>`.

```typescript
// BAD
import { session } from "./api";

// GOOD
import { session } from "@web/api";
```

Rust has its own rule: `rust-imports`.

## No Inline Import Type Queries

Do not use TypeScript import type queries (`import("module").Type` or `typeof import("module")`) in type positions. Import types at the top of the file instead. Indexed access on imported types (for example `Contact["id"]`) is fine.

```typescript
// BAD
type Props = {
  contact: import("@web/types").Contact;
};

// GOOD
import type { Contact } from "@web/types";

type Props = {
  contact: Contact;
};
```
