import { useSyncExternalStore } from "react";

// Two panels at the sides need this much to leave room for the result.
const WIDE = "(min-width: 64rem)";

function subscribe(listener: () => void) {
  const query = window.matchMedia(WIDE);
  query.addEventListener("change", listener);
  return () => query.removeEventListener("change", listener);
}

/** Whether the window has room for panels beside the result. */
export const useWide = () => useSyncExternalStore(subscribe, () => window.matchMedia(WIDE).matches);
