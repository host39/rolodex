import { UpdateNotice } from "@web/components/UpdateNotice";
import { startPwa } from "@web/pwa/release";
import "@fontsource-variable/inter";
import "@fontsource-variable/outfit";
import "@web/styles/index.css";
import { account, codeOf, keys, LOCKED, SIGNED_OUT, UNTRUSTED } from "@web/api";
import { assistant } from "@web/assistant";
import { AppLoading } from "@web/components/AppLoading";
import { ChooseServer, Enroll, SignIn } from "@web/pages/SignIn";
import { Reopen, StartEncryption, Unlock } from "@web/pages/Unlock";
import { Unreachable } from "@web/pages/Unreachable";
import { Workspace } from "@web/pages/Workspace";
import { phonebook } from "@web/phonebook";
import { usePreferences } from "@web/preferences";
import { inApp, onAndroid, paintBars, secretStore, server } from "@web/shell";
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
  leave,
  signOut,
  preferences,
  set,
}: {
  lock: () => Promise<void>;
  leave: (notice: string) => void;
  signOut: () => Promise<void>;
  preferences: ReturnType<typeof usePreferences>[0];
  set: ReturnType<typeof usePreferences>[1];
}) {
  useIdleLock(preferences.lockAfter, lock);
  useSync();
  useEffect(() => {
    // Signing in again asks the person whether to go on.
    const distrust = (event: Event) => leave((event as CustomEvent<string>).detail);
    window.addEventListener(UNTRUSTED, distrust);
    return () => window.removeEventListener(UNTRUSTED, distrust);
  }, [leave]);
  return <Workspace {...{ preferences, set, lock, signOut }} />;
}

/** What the page shows. */
type Stage =
  | { name: "loading" }
  | { name: "failed"; failure: string }
  | { name: "enroll"; enrollment: string }
  | { name: "server"; failure?: string }
  | { name: "kept" }
  | { name: "sign-in"; welcome: Welcome; notice?: string }
  | { name: "locked"; problem?: string }
  | { name: Access };

/** The link of an invitation. The part after `#` never reaches a server. */
function takeEnrollment() {
  const enrollment = new URLSearchParams(window.location.hash.slice(1)).get("enroll");
  if (enrollment) history.replaceState(null, "", window.location.pathname);
  return enrollment;
}

const invited = takeEnrollment();

/** What a locked app shows. A phone asks for a fingerprint before anything else. */
const locked = (): Stage => ({ name: secretStore.isUsed() ? "kept" : "locked" });

function App() {
  const [preferences, set] = usePreferences();
  const [stage, setStage] = useState<Stage>(
    invited ? { name: "enroll", enrollment: invited } : { name: "loading" }
  );

  const greet = useCallback(async (notice?: string) => {
    // A password store that stays locked keeps the key, and the person has to know.
    const problem = await account.forgetSession().then(() => undefined, message);
    if (!server.get()) return setStage({ name: "server" });
    try {
      setStage({ name: "sign-in", welcome: await account.greet(), notice: problem ?? notice });
    } catch (reason) {
      const failure = message(reason);
      setStage(inApp ? { name: "server", failure } : { name: "failed", failure });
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
    // Without it, the app asks for the password the next time.
    await keys.keepUnlocked().catch(() => {});
  }, []);
  const signedIn = useCallback(async () => {
    const access = await keys.open();
    if (access === "unlocked") await unlocked();
    else setStage({ name: access });
  }, [unlocked]);
  const start = useCallback(async () => {
    setStage({ name: "loading" });
    try {
      if (secretStore.isUsed()) setStage({ name: "kept" });
      else if (await account.isSignedIn()) await signedIn();
      else await greet();
    } catch (reason) {
      if (codeOf(reason) === "UNTRUSTED") await greet(message(reason));
      else if (codeOf(reason) !== "SIGNED_OUT")
        setStage({ name: "failed", failure: message(reason) });
    }
  }, [greet, signedIn]);
  const lock = useCallback(async () => {
    await keys.lock();
    // Nothing asks for the person when a computer opens again, so there locking forgets the key.
    const forgotten = onAndroid ? undefined : secretStore.forget();
    // The contacts go from the screen first, because the password store may ask something.
    setStage(locked());
    await forgotten?.catch((reason) => setStage({ name: "locked", problem: message(reason) }));
  }, []);
  const signOut = useCallback(async () => {
    await account.signOut();
    assistant.clear();
    await phonebook.clear();
    await greet();
  }, [greet]);

  /** Goes to the sign-in without the server. The encrypted copy stays. */
  const leave = useCallback(
    (notice: string) => {
      keys.lock();
      assistant.clear();
      phonebook.clear();
      greet(notice);
    },
    [greet]
  );

  // biome-ignore lint/correctness/useExhaustiveDependencies: each page has a background
  useEffect(paintBars, [stage.name]);
  useEffect(() => {
    if (!invited) start();
  }, [start]);
  useEffect(() => {
    const ask = () => setStage((stage) => (stage.name === "unlocked" ? { name: "locked" } : stage));
    const signedOut = () => leave("Your Session Has Ended. Sign In Again.");
    window.addEventListener(LOCKED, ask);
    window.addEventListener(SIGNED_OUT, signedOut);
    return () => {
      window.removeEventListener(LOCKED, ask);
      window.removeEventListener(SIGNED_OUT, signedOut);
    };
  }, [leave]);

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
    case "server":
      return <ChooseServer failure={stage.failure} chosen={() => greet()} />;
    case "kept":
      return (
        <Reopen
          opened={unlocked}
          otherwise={async () =>
            (await account.isSignedIn()) ? setStage({ name: "locked" }) : greet()
          }
        />
      );
    case "sign-in":
      return (
        <SignIn
          welcome={stage.welcome}
          notice={stage.notice}
          signedIn={signedIn}
          chooseServer={inApp ? () => setStage({ name: "server" }) : undefined}
        />
      );
    case "new":
      return <StartEncryption unlocked={unlocked} />;
    case "locked":
      return (
        <Unlock
          problem={"problem" in stage ? stage.problem : undefined}
          {...{ unlocked, signOut }}
        />
      );
    case "unlocked":
      return <Unlocked {...{ preferences, set, lock, leave, signOut }} />;
  }
}

const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <StrictMode>
      <>
        <App />
        <UpdateNotice />
      </>
    </StrictMode>
  );

startPwa();
