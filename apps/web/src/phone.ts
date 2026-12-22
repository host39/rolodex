import type { Media } from "@web/types";
import { useEffect, useRef } from "react";

/** The Android app around this page answers here. Nothing else has it. */
interface PhonePort {
  postMessage: (message: string) => void;
  onmessage: ((event: { data: string }) => void) | null;
}
declare global {
  interface Window {
    rolodexPhone?: PhonePort;
    /** The phone's back button. Answers false when the page has nothing to close. */
    rolodexBack?: () => boolean;
  }
}

const port = window.rolodexPhone;
export const onPhone = Boolean(port);

/** What the phone needs to open the vault. The key is base64. */
export interface PhoneVault {
  url: string;
  token: string;
  key: string;
}
interface Requests {
  status: [Record<never, never>, { connected: boolean; fingerprint: boolean }];
  connect: [{ vault: PhoneVault }, { code: string }];
  unlock: [{ screenLock: boolean }, { code: string }];
  forget: [Record<never, never>, object];
  /** `data` is base64. */
  save: [Media, object];
  bars: [{ color: string; dark: boolean }, object];
}

const waiting = new Map<number, (answer: { error?: string }) => void>();
let last = 0;
if (port)
  port.onmessage = ({ data }) => {
    const { id, ...answer } = JSON.parse(data);
    waiting.get(id)?.(answer);
    waiting.delete(id);
  };

/** Fails with an empty message when the owner cancels. */
export function ask<Action extends keyof Requests>(
  action: Action,
  details: Requests[Action][0]
): Promise<Requests[Action][1]> {
  return new Promise((resolve, reject) => {
    const id = ++last;
    waiting.set(id, (answer) =>
      answer.error === undefined
        ? resolve(answer as Requests[Action][1])
        : reject(Error(answer.error))
    );
    port?.postMessage(JSON.stringify({ id, action, ...details }));
  });
}

const steps: { current: () => void }[] = [];
if (onPhone)
  window.rolodexBack = () => {
    const step = steps.at(-1);
    step?.current();
    return Boolean(step);
  };

/** Paints the phone's bars like the page under them. */
export function paintBars() {
  if (!onPhone) return;
  const root = document.documentElement;
  const color = getComputedStyle(root).getPropertyValue("--canvas");
  ask("bars", { color, dark: root.dataset.theme === "Dark" });
}

/** Gives the phone's back button something to do while `active`. The newest one goes first. */
export function useBack(active: boolean, back: () => void) {
  const latest = useRef(back);
  latest.current = back;
  useEffect(() => {
    if (!active) return;
    steps.push(latest);
    return () => {
      steps.splice(steps.indexOf(latest), 1);
    };
  }, [active]);
}
