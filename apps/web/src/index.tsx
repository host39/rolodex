import "@fontsource-variable/inter";
import "@fontsource-variable/outfit";
import "@web/styles/index.css";
import { account, codeOf, keys, LOCKED, SIGNED_OUT } from "@web/api";
import { AppLoading } from "@web/components/AppLoading";
import { Enroll, SignIn } from "@web/pages/SignIn";
import { StartEncryption, Unlock } from "@web/pages/Unlock";
import { Unreachable } from "@web/pages/Unreachable";
import { Workspace } from "@web/pages/Workspace";
import { usePreferences } from "@web/preferences";
import type { Access, Welcome } from "@web/types";
import { message } from "@web/vault";
import { StrictMode, useCallback, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";

const SYNC_EVERY = 60_000;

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

/** Reads what other devices changed while someone looks at this one. */
function useSync() {
  useEffect(() => {
    const check = () => {
      if (document.visibilityState === "visible") keys.sync().catch(() => {});
    };
    window.addEventListener("focus", check);
    window.addEventListener("online", check);
    document.addEventListener("visibilitychange", check);
    const timer = setInterval(check, SYNC_EVERY);
    return () => {
      window.removeEventListener("focus", check);
      window.removeEventListener("online", check);
      document.removeEventListener("visibilitychange", check);
      clearInterval(timer);
    };
  }, []);
}

function Unlocked({
  lock,
  signOut,
  preferences,
  set,
}: {
  lock: () => Promise<void>;
  signOut: () => Promise<void>;
  preferences: ReturnType<typeof usePreferences>[0];
  set: ReturnType<typeof usePreferences>[1];
}) {
  useIdleLock(preferences.lockAfter, lock);
  useSync();
  return <Workspace {...{ preferences, set, lock, signOut }} />;
}

/** What the page shows. */
type Stage =
  | { name: "loading" }
  | { name: "failed"; failure: string }
  | { name: "enroll"; enrollment: string }
  | { name: "sign-in"; welcome: Welcome; notice?: string }
  | { name: Access };

/** The link of an invitation. The part after `#` never reaches a server. */
function takeEnrollment() {
  const enrollment = new URLSearchParams(window.location.hash.slice(1)).get("enroll");
  if (enrollment) history.replaceState(null, "", window.location.pathname);
  return enrollment;
}

const invited = takeEnrollment();

function App() {
  const [preferences, set] = usePreferences();
  const [stage, setStage] = useState<Stage>(
    invited ? { name: "enroll", enrollment: invited } : { name: "loading" }
  );

  const greet = useCallback(async (notice?: string) => {
    account.forgetSession();
    try {
      setStage({ name: "sign-in", welcome: await account.greet(), notice });
    } catch (reason) {
      setStage({ name: "failed", failure: message(reason) });
    }
  }, []);
  /** The contacts are readable now. A copy from an earlier visit is good enough to start with. */
  const unlocked = useCallback(async () => {
    try {
      await keys.sync();
    } catch (reason) {
      if (codeOf(reason) !== "UNREACHABLE") throw reason;
    }
    setStage({ name: "unlocked" });
  }, []);
  const signedIn = useCallback(async () => {
    const access = await keys.open();
    if (access === "unlocked") await unlocked();
    else setStage({ name: access });
  }, [unlocked]);
  const start = useCallback(async () => {
    setStage({ name: "loading" });
    try {
      if (await account.isSignedIn()) await signedIn();
      else await greet();
    } catch (reason) {
      if (codeOf(reason) !== "SIGNED_OUT") setStage({ name: "failed", failure: message(reason) });
    }
  }, [greet, signedIn]);
  const lock = useCallback(async () => {
    await keys.lock();
    setStage({ name: "locked" });
  }, []);
  const signOut = useCallback(async () => {
    await account.signOut();
    await greet();
  }, [greet]);

  useEffect(() => {
    if (!invited) start();
  }, [start]);
  useEffect(() => {
    const locked = () =>
      setStage((stage) => (stage.name === "unlocked" ? { name: "locked" } : stage));
    const signedOut = () => {
      keys.lock();
      greet("Your Session Has Ended. Sign In Again.");
    };
    window.addEventListener(LOCKED, locked);
    window.addEventListener(SIGNED_OUT, signedOut);
    return () => {
      window.removeEventListener(LOCKED, locked);
      window.removeEventListener(SIGNED_OUT, signedOut);
    };
  }, [greet]);

  switch (stage.name) {
    case "loading":
      return <AppLoading />;
    case "failed":
      return <Unreachable failure={stage.failure} retry={start} />;
    case "enroll":
      return (
        <Enroll
          enrollment={stage.enrollment}
          done={() => greet("Your Password Is Saved. Sign In With It.")}
        />
      );
    case "sign-in":
      return <SignIn welcome={stage.welcome} notice={stage.notice} signedIn={signedIn} />;
    case "new":
      return <StartEncryption unlocked={unlocked} />;
    case "locked":
      return <Unlock {...{ unlocked, signOut }} />;
    case "unlocked":
      return <Unlocked {...{ preferences, set, lock, signOut }} />;
  }
}

const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>
  );
