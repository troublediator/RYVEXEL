import { useCallback, useEffect, useRef, useState } from "react";
import { toAppError, type AppError, type ScanSessionRecord } from "../types/ipc";
import { cancelScan, listenProgress, pauseScan, resumeScan } from "./ipc";

type TaskResult = { session: ScanSessionRecord };

/** Shared start, pause, resume, cancel and polling state for scan pages. */
export function useScanTask<T extends TaskResult>(options: {
  load: (sessionId: string) => Promise<T>;
  progressEvent: string;
  doneEvent: string;
  startError: string;
  actionError: string;
  onError: (error: AppError | null) => void;
}) {
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [result, setResult] = useState<T | null>(null);
  const [busy, setBusy] = useState(false);
  const [paused, setPaused] = useState(false);
  const [pending, setPending] = useState(false);
  const [progressPath, setProgressPath] = useState("");
  const latest = useRef(options);
  const inFlight = useRef(false);
  const startedHere = useRef(false);
  const { progressEvent, doneEvent } = options;

  useEffect(() => {
    latest.current = options;
  });

  const apply = useCallback((value: T) => {
    setResult(value);
    setSessionId(value.session.id);
    setBusy(value.session.status === "running");
    setPaused(value.session.status === "paused");
  }, []);

  /** Adopt a session loaded on mount unless the user already started one. */
  const adopt = useCallback(
    (value: T) => {
      if (!startedHere.current) {
        apply(value);
      }
    },
    [apply],
  );

  useEffect(() => {
    if (!sessionId || !busy) {
      return;
    }
    let disposed = false;
    let loading = false;
    let again = false;
    const stops: Array<() => void> = [];

    const refresh = () => {
      if (disposed) {
        return;
      }
      if (loading) {
        again = true;
        return;
      }
      loading = true;
      latest.current
        .load(sessionId)
        .then((value) => {
          if (!disposed) {
            apply(value);
          }
        })
        .catch((reason: unknown) => {
          if (!disposed) {
            latest.current.onError(toAppError(reason, latest.current.actionError));
          }
        })
        .finally(() => {
          loading = false;
          if (again) {
            again = false;
            refresh();
          }
        });
    };

    const subscribe = (event: string, handler: (path: string) => void) => {
      listenProgress(event, (payload) => {
        if (!disposed && payload.sessionId === sessionId) {
          handler(payload.currentPath);
        }
      })
        .then((stop) => {
          if (disposed) {
            stop();
          } else {
            stops.push(stop);
          }
        })
        .catch(() => undefined);
    };

    subscribe(progressEvent, setProgressPath);
    for (const event of [doneEvent, "scan:cancelled", "scan:paused", "scan:error"]) {
      subscribe(event, refresh);
    }
    const timer = window.setInterval(refresh, 500);
    refresh();
    return () => {
      disposed = true;
      window.clearInterval(timer);
      stops.forEach((stop) => stop());
    };
  }, [apply, busy, doneEvent, progressEvent, sessionId]);

  async function guarded(action: () => Promise<void>, fallback: string) {
    if (inFlight.current) {
      return;
    }
    inFlight.current = true;
    setPending(true);
    latest.current.onError(null);
    try {
      await action();
    } catch (reason: unknown) {
      latest.current.onError(toAppError(reason, fallback));
    } finally {
      inFlight.current = false;
      setPending(false);
    }
  }

  return {
    sessionId,
    result,
    setResult,
    busy,
    paused,
    pending,
    progressPath,
    adopt,
    start: (begin: () => Promise<{ sessionId: string }>, onStarted?: () => void) =>
      guarded(async () => {
        const started = await begin();
        startedHere.current = true;
        onStarted?.();
        setProgressPath("");
        setSessionId(started.sessionId);
        setPaused(false);
        setBusy(true);
      }, options.startError),
    pause: () =>
      guarded(async () => {
        if (sessionId) {
          await pauseScan(sessionId);
        }
      }, options.actionError),
    resume: () =>
      guarded(async () => {
        if (sessionId) {
          await resumeScan(sessionId);
          setPaused(false);
          setBusy(true);
        }
      }, options.actionError),
    cancel: () =>
      guarded(async () => {
        if (sessionId) {
          await cancelScan(sessionId);
          apply(await latest.current.load(sessionId));
        }
      }, options.actionError),
  };
}
