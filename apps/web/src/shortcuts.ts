import { useEffect, useRef } from "react";

/** The name of a pressed key, or nothing when the page or a text field handles it. */
function pressed(event: KeyboardEvent) {
  if (event.defaultPrevented || event.altKey || event.isComposing) return;
  const target = event.target as HTMLElement;
  const command = event.ctrlKey || event.metaKey;
  if (!command && target.closest("input:not([type=checkbox]), textarea, select")) return;
  // Enter and Space on a focused button already press it.
  if (event.key === "Enter" && target.closest("button, a")) return;
  const key = event.key.toLowerCase();
  const shift = event.shiftKey && /^[a-z]$/.test(key);
  return `${command ? "ctrl+" : ""}${shift ? "shift+" : ""}${key}`;
}

/**
 * Runs an action for a key such as `c`, `shift+a`, `ctrl+k`, or a pair pressed in turn such as
 * `v l`. Only `ctrl` keys work while someone types.
 */
export function useShortcuts(actions: Record<string, () => void>, enabled = true) {
  const latest = useRef(actions);
  latest.current = actions;
  useEffect(() => {
    if (!enabled) return;
    let first = "";
    let timer: ReturnType<typeof setTimeout> | undefined;
    const press = (event: KeyboardEvent) => {
      const name = pressed(event);
      if (!name) return;
      const action = latest.current[`${first} ${name}`] ?? latest.current[name];
      const starts = Object.keys(latest.current).some((item) => item.startsWith(`${name} `));
      first = !action && starts ? name : "";
      clearTimeout(timer);
      timer = setTimeout(() => {
        first = "";
      }, 1000);
      if (!action) return;
      event.preventDefault();
      action();
    };
    document.addEventListener("keydown", press);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("keydown", press);
    };
  }, [enabled]);
}
