import { useApplyTheme } from "../features/theme/useApplyTheme";

const APP_NAME = "LimpaWin";

export function App() {
  useApplyTheme();
  return (
    <main className="flex h-full items-center justify-center">
      <h1 className="font-display text-2xl font-semibold">{APP_NAME}</h1>
    </main>
  );
}
