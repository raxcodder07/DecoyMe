import { invoke, isTauri } from "@tauri-apps/api/core";

export const native = isTauri();
export async function command<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  if (!native) throw new Error("This action is available in the DecoyMe desktop app.");
  return invoke<T>(name, args);
}
