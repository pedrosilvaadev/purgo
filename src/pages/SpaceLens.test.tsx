import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { Shell } from "../app/App";
import { seriesColor, SERIES_SLOTS } from "../components/Sunburst";
import { useNavigation } from "../features/navigation/store";
import { TREE_DEPTH, useSpaceLensStore, type TreeNode } from "../features/spaceLens/store";
import { useLanguageStore } from "../i18n";
import { GB, mockBackend, renderWithProviders } from "../test/utils";

function node(
  name: string | null,
  bytes: number,
  children: TreeNode[] = [],
  hasMore = false,
): TreeNode {
  return {
    name,
    path: name === null ? null : `C:\\Users\\me\\${name}`,
    bytes,
    isDir: children.length > 0 || hasMore,
    merged: name === null ? 7 : 0,
    children,
    hasMore,
  };
}

const videos = node("Videos", 6 * GB, [node("movie.mkv", 6 * GB)]);
const code = node("code", 3 * GB, [], true);
const profile: TreeNode = {
  ...node("me", 10 * GB, [videos, code, node(null, GB)]),
  path: "C:\\Users\\me",
};
const codeTree = node("code", 3 * GB, [node("app", 3 * GB, [], true)]);

let calls: { cmd: string; args: Record<string, unknown> }[] = [];

beforeEach(() => {
  calls = [];
  useLanguageStore.getState().setPreference("en");
  useSpaceLensStore.setState({ status: "idle", root: null, stack: [], error: null });
  useNavigation.setState({ channel: "spaceLens" });
  mockBackend({
    get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 9 * GB }),
    get_dry_run: () => ({ enabled: false, forcedByCli: false }),
    build_tree: (args) => {
      calls.push({ cmd: "build_tree", args });
      return { root: args.path === null ? profile : codeTree, errors: 0 };
    },
  });
});

describe("disk map", () => {
  it("maps the user folder and lists its contents largest first with shares", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "User folder" }));

    const list = await screen.findByRole("list", { name: "Contents of me" });
    expect(calls[0]?.args).toEqual({ path: null, depth: TREE_DEPTH });
    const rows = within(list).getAllByRole("listitem");
    expect(rows.map((r) => r.textContent)).toEqual([
      expect.stringContaining("Videos6 GB60%"),
      expect.stringContaining("code3 GB30%"),
      expect.stringContaining("Others (7 items)1 GB10%"),
    ]);
    expect(within(rows[2] as HTMLElement).queryByRole("button")).not.toBeInTheDocument();
  });

  it("opens loaded folders locally and fetches deeper ones, with a breadcrumb back", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "User folder" }));

    await userEvent.click(await screen.findByRole("button", { name: "Videos" }));
    expect(screen.getByRole("list", { name: "Contents of Videos" })).toBeInTheDocument();
    expect(calls).toHaveLength(1);

    await userEvent.click(screen.getByRole("button", { name: "me" }));
    await userEvent.click(screen.getByRole("button", { name: "code" }));
    expect(await screen.findByRole("list", { name: "Contents of code" })).toBeInTheDocument();
    expect(calls[1]?.args).toEqual({ path: "C:\\Users\\me\\code", depth: TREE_DEPTH });

    const crumbs = screen.getByRole("navigation", { name: "Path" });
    expect(
      within(crumbs)
        .getAllByRole("button")
        .map((b) => b.textContent),
    ).toEqual(["me", "code"]);
  });

  it("can map the whole system drive", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "Drive C:" }));
    expect(calls[0]?.args).toEqual({ path: "C:\\", depth: TREE_DEPTH });
  });
});

describe("slice colors", () => {
  it("uses the categorical slots in order, then gray, and gray for others", () => {
    expect(seriesColor(0, videos)).toBe("var(--lw-series-1)");
    expect(seriesColor(SERIES_SLOTS - 1, videos)).toBe("var(--lw-series-6)");
    expect(seriesColor(SERIES_SLOTS, videos)).toBe("var(--lw-series-other)");
    expect(seriesColor(0, node(null, 1))).toBe("var(--lw-series-other)");
  });
});
