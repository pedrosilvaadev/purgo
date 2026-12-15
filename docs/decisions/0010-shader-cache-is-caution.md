# 0010. Shader cache is a caution category

- Status: accepted
- Date: 2026-12-15

## Context

`shader-cache` (D3DSCache, NVIDIA DXCache and GLCache, AMD DxCache) was `safe`, `autoSafe` and
checked by default, so the simple scan level and the scheduled auto clean (ADR 0006) emptied it.
The drivers rebuild it, but only by compiling the shaders again the next time each game runs,
which shows up as stutter during the first match. The gaming discovery
(`docs/gaming/discovery.md`, section 6) flagged it.

## Decision

- `shader-cache` becomes `risk: caution`, `autoSafe: false`, `defaultChecked: false`, with a note
  that games may stutter while the cache is rebuilt.
- ADR 0008 rules apply unchanged: it is scanned from the medium level up and auto clean no
  longer reaches it.

## Consequences

- The simple scan finds less space. Users who want the space back pick the medium level and check
  the category.
