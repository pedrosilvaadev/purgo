import { useTranslation } from "react-i18next";
import { useApplyTheme } from "../features/theme/useApplyTheme";

export function App() {
  useApplyTheme();
  const { t } = useTranslation();
  return (
    <main className="flex h-full flex-col items-center justify-center gap-1">
      <h1 className="font-display text-2xl font-semibold">{t("app.name")}</h1>
      <p className="text-muted">{t("app.tagline")}</p>
    </main>
  );
}
