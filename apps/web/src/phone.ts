import { useEffect, useRef } from "react";

declare global {
  interface Window {
    /** The phone's back button. Answers false when the page has nothing to close. */
    rolodexBack?: () => boolean;
  }
}

const steps: { current: () => void }[] = [];
window.rolodexBack = () => {
  const step = steps.at(-1);
  step?.current();
  return Boolean(step);
};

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
