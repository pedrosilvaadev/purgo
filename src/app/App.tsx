import { useTranslation } from "react-i18next";
import { DiskHeader } from "../components/DiskHeader";
import { DryRunBadge } from "../components/DryRunBadge";
import { Sidebar } from "../components/Sidebar";
import type { ChannelId } from "../features/navigation/channels";
import { useNavigation } from "../features/navigation/store";
import { useChannelShortcuts } from "../features/navigation/useChannelShortcuts";
import { useApplyTheme } from "../features/theme/useApplyTheme";
import { CleanDialog } from "../components/CleanDialog";
import { CategoryList } from "../pages/CategoryList";
import { ComingSoon } from "../pages/ComingSoon";
import { Duplicates } from "../pages/Duplicates";
import { LargeFiles } from "../pages/LargeFiles";
import { NodeModules } from "../pages/NodeModules";
import { RecycleBin } from "../pages/RecycleBin";
import { Settings } from "../pages/Settings";
import { SpaceLens } from "../pages/SpaceLens";
import { SmartScan } from "../pages/SmartScan";
import { Startup } from "../pages/Startup";
import { UpdateBanner } from "../components/UpdateBanner";
import { Background } from "../features/schedule/Background";
import { useSettingsSync } from "../features/settings/hooks";
import { Providers } from "./providers";

function Page({ channel }: { channel: ChannelId }) {
  switch (channel) {
    case "smartScan":
      return <SmartScan />;
    case "system":
    case "dev":
    case "apps":
    case "browsers":
      return <CategoryList group={channel} />;
    case "largeFiles":
      return <LargeFiles />;
    case "nodeModules":
      return <NodeModules />;
    case "duplicates":
      return <Duplicates />;
    case "spaceLens":
      return <SpaceLens />;
    case "startup":
      return <Startup />;
    case "recycleBin":
      return <RecycleBin />;
    case "settings":
      return <Settings />;
    default:
      return <ComingSoon />;
  }
}

export function Shell() {
  useApplyTheme();
  useSettingsSync();
  useChannelShortcuts();
  const { t } = useTranslation();
  const channel = useNavigation((s) => s.channel);

  return (
    <div className="flex h-full">
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col">
        <UpdateBanner />
        <header className="flex h-16 shrink-0 items-center justify-between gap-4 border-b border-line bg-surface px-6">
          <h1 className="font-display text-xl font-semibold">{t(`nav.${channel}`)}</h1>
          <div className="flex items-center gap-4">
            <DryRunBadge />
            <DiskHeader />
          </div>
        </header>
        <main className="min-h-0 flex-1 overflow-auto">
          <Page channel={channel} />
        </main>
        <CleanDialog />
      </div>
    </div>
  );
}

export function App() {
  return (
    <Providers>
      <Background />
      <Shell />
    </Providers>
  );
}
