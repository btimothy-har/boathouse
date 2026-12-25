import { useEffect, useState } from "preact/hooks";

/** How long to wait between two looks at something that has no feed. */
export const POLL = 1500;

/** Runs `read` over and over while the page is looked at. It answers with how long to wait until the next time. */
export function usePolling(read: (stopped: () => boolean) => Promise<number>): string | null {
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    async function turn() {
      let wait = POLL;
      if (document.visibilityState === "visible") {
        try {
          wait = await read(() => stopped);
          if (!stopped) setFailure(null);
        } catch (error) {
          if (!stopped) setFailure(error instanceof Error ? error.message : "That did not work.");
        }
      }
      if (!stopped) timer = setTimeout(turn, wait);
    }
    void turn();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [read]);
  return failure;
}
