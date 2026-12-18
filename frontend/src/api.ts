import { useEffect, useState } from "react";

export type RecordData = Record<string, unknown>;

function record(value: unknown): value is RecordData {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}
export const object = (value: unknown): RecordData =>
  record(value) ? value : {};
export const records = (value: unknown): RecordData[] =>
  Array.isArray(value)
    ? value.filter((entry) => entry && typeof entry === "object").map(object)
    : [];
export const text = (value: unknown, fallback = "Unavailable"): string =>
  typeof value === "string" ? value : fallback;
export const numeric = (value: unknown): number | undefined =>
  typeof value === "number" && Number.isSafeInteger(value) ? value : undefined;
export const display = (value: unknown): string =>
  typeof value === "number" || typeof value === "boolean"
    ? String(value)
    : text(value);
export const human = (value: unknown): string =>
  text(value).replaceAll("_", " ");
export const formatted = (value: unknown): string =>
  JSON.stringify(value, null, 2) ?? "";
export const time = (value: unknown): string => {
  const seconds = numeric(value);
  return seconds === undefined
    ? "Unavailable"
    : new Date(seconds * 1000).toLocaleString();
};

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

export interface Operator {
  csrf: string;
  expires_at: number;
  scoped?: boolean;
}
export function operator(value: unknown): Operator {
  const record = object(value);
  const csrf = text(record.csrf, "");
  const expiry = numeric(record.expires_at);
  if (!/^[a-f0-9]{64}$/.test(csrf) || expiry === undefined) {
    throw new Error("The workstation returned an invalid session.");
  }
  return { csrf, expires_at: expiry, scoped: record.scoped === true };
}

export async function api(
  path: string,
  options?: { signal?: AbortSignal; body?: unknown; csrf?: string },
): Promise<RecordData> {
  const response = await fetch(`/api/v1${path}`, {
    credentials: "same-origin",
    ...(options?.signal ? { signal: options.signal } : {}),
    method: options?.body === undefined ? "GET" : "POST",
    headers: {
      ...(options?.body === undefined
        ? {}
        : { "Content-Type": "application/json" }),
      ...(options?.csrf ? { "X-Writwell-CSRF": options.csrf } : {}),
    },
    ...(options?.body === undefined
      ? {}
      : { body: JSON.stringify(options.body) }),
  });
  if (response.status === 204) return {};
  let value: unknown;
  try {
    value = await response.json();
  } catch {
    throw new ApiError(
      response.status,
      "The workstation returned an unreadable response.",
    );
  }
  const parsed = object(value);
  if (!response.ok)
    throw new ApiError(
      response.status,
      text(object(parsed.error).message, "The request failed."),
    );
  if (value === null || typeof value !== "object" || Array.isArray(value))
    throw new Error("The workstation response was invalid.");
  return parsed;
}

export function useResource(path: string | null, epoch = 0) {
  const [state, setState] = useState<{
    path: string | null;
    data?: RecordData | undefined;
    error?: string;
    loading: boolean;
    epoch?: number;
  }>({ path, loading: true });
  useEffect(() => {
    if (!path) return;
    const controller = new AbortController();
    setState((prior) => ({
      path,
      data: prior.path === path ? prior.data : undefined,
      loading: true,
      epoch,
    }));
    api(path, { signal: controller.signal }).then(
      (data) => setState({ path, data, loading: false }),
      (error: unknown) => {
        if (!controller.signal.aborted)
          setState((prior) => ({
            path,
            data: prior.path === path ? prior.data : undefined,
            loading: false,
            error: error instanceof Error ? error.message : "Connection lost.",
          }));
      },
    );
    return () => controller.abort();
  }, [path, epoch]);
  if (state.path !== path) return { path, loading: path !== null };
  return state;
}

export function saveJson(name: string, value: unknown) {
  const href = URL.createObjectURL(
    new Blob([formatted(value)], { type: "application/json" }),
  );
  const download = document.createElement("a");
  download.href = href;
  download.download = name;
  download.click();
  window.setTimeout(() => URL.revokeObjectURL(href), 1000);
}
