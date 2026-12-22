import "@fontsource-variable/inter";
import "@fontsource-variable/outfit";
import "@web/styles/index.css";
import { LOCKED, session } from "@web/api";
import { AppLoading } from "@web/components/AppLoading";
import { PhoneUnlock } from "@web/pages/PhoneUnlock";
import { Unlock } from "@web/pages/Unlock";
import { Unreachable } from "@web/pages/Unreachable";
import { Workspace } from "@web/pages/Workspace";
import { onPhone } from "@web/phone";
import { usePreferences } from "@web/preferences";
import { message } from "@web/vault";
import { StrictMode, useCallback, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";

const CHECK_EVERY = 60_000;

/** Locks after some minutes without a key, a click, or a scroll. */
function useIdleLock(minutes: number, lock: () => Promise<void>) {
  useEffect(() => {
    if (!minutes) return;
    let last = Date.now();
    const check = () => {
      if (Date.now() - last >= minutes * 60_000) lock().catch(() => {});
    };
    // A sleeping computer runs no timers, so the first input after it wakes checks too.
    const active = () => {
      check();
      last = Date.now();
    };
    const events = ["pointerdown", "pointermove", "keydown", "wheel", "touchmove"];
    for (const name of events) window.addEventListener(name, active, { passive: true });
    document.addEventListener("visibilitychange", check);
    const timer = setInterval(check, 10_000);
    return () => {
      for (const name of events) window.removeEventListener(name, active);
      document.removeEventListener("visibilitychange", check);
      clearInterval(timer);
    };
  }, [minutes, lock]);
}

function Unlocked({
  lock,
  preferences,
  set,
}: { lock: () => Promise<void> } & {
  preferences: ReturnType<typeof usePreferences>[0];
  set: ReturnType<typeof usePreferences>[1];
}) {
  useIdleLock(preferences.lockAfter, lock);
  return <Workspace {...{ preferences, set, lock }} />;
}

function App() {
  const [preferences, set] = usePreferences();
  const [unlocked, setUnlocked] = useState<boolean>();
  const [failure, setFailure] = useState<string>();

  const open = useCallback(() => {
    setFailure(undefined);
    session
      .read()
      .then((state) => setUnlocked(state.unlocked))
      .catch((reason) => setFailure(message(reason)));
  }, []);

  useEffect(() => {
    const locked = () => setUnlocked(false);
    open();
    // The session can end on its own, so the page asks again while someone can see it.
    const check = () => {
      if (document.visibilityState !== "visible") return;
      session
        .read()
        .then((state) => state.unlocked || locked())
        .catch(() => {});
    };
    window.addEventListener(LOCKED, locked);
    document.addEventListener("visibilitychange", check);
    const timer = setInterval(check, CHECK_EVERY);
    return () => {
      window.removeEventListener(LOCKED, locked);
      document.removeEventListener("visibilitychange", check);
      clearInterval(timer);
    };
  }, [open]);

  const lock = useCallback(async () => {
    try {
      await session.lock();
    } finally {
      // Hide the contacts even when the service does not answer.
      setUnlocked(false);
    }
  }, []);

  if (unlocked === undefined)
    return failure ? <Unreachable failure={failure} retry={open} /> : <AppLoading />;
  const Closed = onPhone ? PhoneUnlock : Unlock;
  if (!unlocked) return <Closed unlocked={() => setUnlocked(true)} />;
  return <Unlocked {...{ preferences, set, lock }} />;
}

const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>
  );
