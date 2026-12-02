import { useEffect } from "react";
import { channelForNumber } from "./channels";
import { useNavigation } from "./store";

/** Ctrl+0..9 switches channels (PLAN.md section 6). */
export function useChannelShortcuts() {
  const go = useNavigation((s) => s.go);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) return;
      if (!/^[0-9]$/.test(event.key)) return;
      const channel = channelForNumber(Number(event.key));
      if (channel === undefined) return;
      event.preventDefault();
      go(channel);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [go]);
}
