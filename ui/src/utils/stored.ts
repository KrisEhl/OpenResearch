import { useState } from "react";

function readStored<T>(key: string, parse: (saved: unknown) => T | null): T | null {
  try {
    const raw = localStorage.getItem(key);
    return raw === null ? null : parse(JSON.parse(raw));
  } catch {
    return null;
  }
}

export function useStored<T>(key: string, parse: (saved: unknown) => T | null): [T | null, (next: T | null) => void] {
  const [stored, setStored] = useState(() => ({ key, value: readStored(key, parse) }));
  const current = stored.key === key ? stored : { key, value: readStored(key, parse) };
  if (current !== stored) setStored(current);
  const store = (value: T | null) => {
    setStored({ key, value });
    try {
      if (value === null) localStorage.removeItem(key);
      else localStorage.setItem(key, JSON.stringify(value));
    } catch {}
  };
  return [current.value, store];
}
