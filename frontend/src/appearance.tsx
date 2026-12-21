import { useLayoutEffect, useState } from "react";

type Appearance = "dark" | "light" | "system";
const preference = "writwell.appearance";

export function useAppearance() {
  const [appearance, setAppearance] = useState<Appearance>(() => {
    try {
      const stored = localStorage.getItem(preference);
      return stored === "light" || stored === "system" ? stored : "dark";
    } catch {
      return "dark";
    }
  });
  useLayoutEffect(() => {
    document.documentElement.dataset.appearance = appearance;
    try {
      localStorage.setItem(preference, appearance);
    } catch {
      // A blocked preference store leaves the current selection in memory.
    }
  }, [appearance]);
  return { appearance, setAppearance };
}

export type AppearancePreferences = ReturnType<typeof useAppearance>;
