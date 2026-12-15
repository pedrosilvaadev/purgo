import fs from "node:fs";
import { $, browser, expect } from "@wdio/globals";
import { bytesOf, loadFakeProfile } from "../support/fake-profile";

/** HoldButton asks for 1.5 s (PLAN.md section 4); the extra time absorbs the driver's latency. */
const HOLD_MS = 1500 + 500;
const MIB = 1024 * 1024;

/** Same as `formatSize` in the app, for whole megabytes: 5 MiB reads "5 MB". */
function megabytes(bytes: number): string {
  return `${String(bytes / MIB)} MB`;
}

async function setChecked(label: string, on: boolean) {
  const box = await $(`input[aria-label="${label}"]`);
  await box.waitForClickable();
  if ((await box.isSelected()) !== on) await box.click();
  if (on) await expect(box).toBeSelected();
  else await expect(box).not.toBeSelected();
}

describe("smart scan flow (simulation on a fake profile)", () => {
  const profile = loadFakeProfile();
  const total = bytesOf(profile, "user-temp", "npm", "python");
  const dev = bytesOf(profile, "npm", "python");

  it("analyzes the fake profile and reports the recoverable total", async () => {
    // The button only reads "Analyze" once settings.json switched the app to English.
    const analyze = await $("button=Analyze");
    await analyze.waitForClickable({ timeout: 30_000 });
    await analyze.click();

    const recoverable = await $(
      "//p[normalize-space()='Recoverable in total']/following-sibling::p",
    );
    await recoverable.waitForDisplayed({ timeout: 60_000 });
    await expect(recoverable).toHaveText(megabytes(total));

    const development = await $("//h2[normalize-space()='Development']/ancestor::div[2]");
    await expect(development).toHaveText(expect.stringContaining(megabytes(dev)));
  });

  it("selects categories in the Development channel", async () => {
    await $("button=Review Development").click();
    const list = await $('[role="list"][aria-label="Development"]');
    await list.waitForDisplayed();

    await setChecked("npm cache", true);
    await setChecked("Python caches (pip, uv, Poetry)", true);
    const footer = await $("footer p");
    await expect(footer).toHaveText(
      expect.stringContaining(`Selected: ${megabytes(dev)} (2 items)`),
    );

    // Leaving one category out lowers the total, putting it back restores it.
    await setChecked("Python caches (pip, uv, Poetry)", false);
    await expect(footer).toHaveText(
      expect.stringContaining(`Selected: ${megabytes(bytesOf(profile, "npm"))} (1 item)`),
    );
    await setChecked("Python caches (pip, uv, Poetry)", true);
    await expect(footer).toHaveText(expect.stringContaining(`Selected: ${megabytes(dev)}`));
    await expect(footer).toHaveText(expect.stringContaining("Destination: Permanent"));
  });

  it("confirms as a simulation and shows what would be freed", async () => {
    await $("footer").$("button=Clean").click();

    const dialog = await $('[role="dialog"]');
    await dialog.waitForDisplayed();
    await expect(dialog).toHaveText(expect.stringContaining("Confirm cleanup"));
    await expect(dialog).toHaveText(
      expect.stringContaining("Simulation mode: nothing will be deleted."),
    );
    await expect(dialog).toHaveText(expect.stringContaining("Destination: Permanent"));
    await expect(dialog).toHaveText(
      expect.stringMatching(new RegExp(`Total\\s+${megabytes(dev)}`)),
    );

    // A permanent cleanup is confirmed by holding the button down.
    const hold = await dialog.$("button=Hold to simulate");
    await hold.waitForClickable();
    await browser
      .action("pointer", { parameters: { pointerType: "mouse" } })
      .move({ origin: hold })
      .down()
      .pause(HOLD_MS)
      .up()
      .perform();
    await browser.releaseActions();

    const result = await $('[role="dialog"]');
    await expect(result).toHaveText(expect.stringContaining("Simulation finished"), {
      wait: 30_000,
    });
    await expect(result).toHaveText(expect.stringContaining(`${megabytes(dev)} would be freed`));
    await result.$("button=Done").click();
    await expect($('[role="dialog"]')).not.toBeDisplayed();
  });

  it("records the simulation in the history and leaves every file in place", async () => {
    await browser.waitUntil(() => fs.existsSync(profile.historyFile), {
      timeout: 15_000,
      timeoutMsg: `${profile.historyFile} was not written`,
    });
    const entries = fs
      .readFileSync(profile.historyFile, "utf8")
      .split(/\r?\n/)
      .filter((line) => line.trim() !== "")
      .map((line) => JSON.parse(line) as Record<string, unknown>);
    expect(entries).toHaveLength(1);
    const [entry] = entries;
    expect(entry).toMatchObject({
      dryRun: true,
      cancelled: false,
      destination: "permanent",
      freedBytes: dev,
    });
    expect([...(entry?.categories as string[])].sort()).toEqual(["npm", "python"]);

    // Simulation: not a single fake file may be gone or changed, not even the selected ones.
    for (const file of profile.files) {
      expect(fs.statSync(file.path).size).toBe(file.bytes);
    }
  });
});
