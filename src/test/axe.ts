import axe, { type AxeResults } from "axe-core";
import { expect } from "vitest";

/**
 * Runs axe-core on `container` and fails with a readable list of violations.
 *
 * axe-core is used directly (instead of `vitest-axe`, last released in 2022 and not maintained
 * for Vitest 3+): the wrapper only adds a matcher, so a 15-line helper is enough.
 *
 * Two rules are off because jsdom cannot evaluate them:
 * - `color-contrast`: jsdom has no layout or painting. Contrast is verified from the CSS tokens
 *   instead (see the 7.3 report and the comment at the top of `src/styles/index.css`).
 * - `region`: it needs a full page; components rendered alone have no landmarks by design.
 *   The full `Shell` test keeps the landmark rules on.
 */
/**
 * axe-core refuses to start while another run is going. A test that times out leaves its run
 * going, so runs are queued: a slow test fails alone instead of failing every test after it.
 */
let queue: Promise<unknown> = Promise.resolve();

export async function expectNoA11yViolations(
  container: Element = document.body,
  { fullPage = false }: { fullPage?: boolean } = {},
): Promise<void> {
  const run = queue.then(() =>
    axe.run(container, {
      rules: {
        "color-contrast": { enabled: false },
        region: { enabled: fullPage },
      },
    }),
  );
  queue = run.catch(() => undefined);
  const results: AxeResults = await run;
  const report = results.violations
    .map(
      (v) =>
        `${v.id} (${v.impact ?? "?"}): ${v.help}\n` +
        v.nodes.map((n) => `  ${n.html}\n    ${n.failureSummary ?? ""}`).join("\n"),
    )
    .join("\n\n");
  expect(report).toBe("");
}
