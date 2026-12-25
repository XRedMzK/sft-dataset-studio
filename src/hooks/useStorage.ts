import { useEffect, useState } from "react";
import { checkStorage } from "../lib/storage";
import type { StorageState } from "../types/storage";

export function useStorage() {
  const [state, setState] = useState<StorageState>({ phase: "checking" });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let current = true;
    void checkStorage().then((result) => {
      if (current) setState(result);
    });
    return () => {
      current = false;
    };
  }, [attempt]);

  function retry() {
    setState({ phase: "checking" });
    setAttempt((previous) => previous + 1);
  }

  return { state, retry };
}
