import { useTranslation } from "react-i18next";
import { FOOTER_CHANNELS, MAIN_CHANNELS, type Channel } from "../features/navigation/channels";
import { useNavigation } from "../features/navigation/store";
import { cx } from "../lib/cx";
import { BroomIcon } from "./icons";

function NavItem({ channel }: { channel: Channel }) {
  const { t } = useTranslation();
  const active = useNavigation((s) => s.channel === channel.id);
  const go = useNavigation((s) => s.go);
  const shortcut =
    channel.number === undefined ? undefined : t("nav.shortcut", { key: channel.number });

  return (
    <li>
      <button
        type="button"
        onClick={() => {
          go(channel.id);
        }}
        aria-current={active ? "page" : undefined}
        aria-keyshortcuts={channel.number === undefined ? undefined : `Control+${channel.number}`}
        className={cx(
          "group relative flex h-9 w-full items-center gap-3 rounded-control px-2.5 text-left transition-colors",
          active
            ? "bg-accent-soft font-semibold text-text before:absolute before:inset-y-1.5 before:left-0 before:w-[3px] before:rounded-full before:bg-accent before:shadow-glow before:content-['']"
            : "text-muted hover:bg-surface-2 hover:text-text",
        )}
      >
        <span className={cx("shrink-0", active && "text-accent")}>{channel.icon}</span>
        <span className="min-w-0 flex-1 truncate">{t(`nav.${channel.id}`)}</span>
        {shortcut !== undefined && (
          <span className="font-mono text-[11px] text-muted tabular-nums opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100">
            {shortcut}
          </span>
        )}
      </button>
    </li>
  );
}

export function Sidebar() {
  const { t } = useTranslation();
  return (
    <nav
      aria-label={t("nav.label")}
      className="flex w-60 shrink-0 flex-col glass border-r border-line px-3 py-4"
    >
      <div className="mb-5 flex items-center gap-2 px-2.5">
        <span className="grid size-8 place-items-center rounded-control bg-(image:--lw-grad) text-on-accent shadow-glow">
          <BroomIcon size={18} />
        </span>
        <span className="font-display text-[17px] font-semibold">{t("app.name")}</span>
      </div>
      <ul className="flex flex-col gap-0.5">
        {MAIN_CHANNELS.map((channel) => (
          <NavItem key={channel.id} channel={channel} />
        ))}
      </ul>
      <ul className="mt-auto flex flex-col gap-0.5 border-t border-line pt-3">
        {FOOTER_CHANNELS.map((channel) => (
          <NavItem key={channel.id} channel={channel} />
        ))}
      </ul>
    </nav>
  );
}
