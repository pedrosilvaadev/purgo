import { create } from "zustand";
import type { ChannelId } from "./channels";

interface NavigationState {
  channel: ChannelId;
  go: (channel: ChannelId) => void;
}

export const useNavigation = create<NavigationState>()((set) => ({
  channel: "smartScan",
  go: (channel) => {
    set({ channel });
  },
}));
