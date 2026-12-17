// Where the extension keeps its pairing: chrome.storage.local, which only
// the extension can read. The token is the device's only credential; the
// host keeps just its hash.

import { storedPairing, type Pairing } from "./pairing.js";

export const PAIRING_KEY = "pairing";

export interface Storage {
  get(key: string): Promise<Record<string, unknown>>;
  set(items: Record<string, unknown>): Promise<void>;
  remove(key: string): Promise<void>;
}

export async function loadPairing(storage: Storage): Promise<Pairing | undefined> {
  const items = await storage.get(PAIRING_KEY);
  return storedPairing(items[PAIRING_KEY]);
}

export async function savePairing(storage: Storage, pairing: Pairing): Promise<void> {
  await storage.set({ [PAIRING_KEY]: pairing });
}

export async function forgetPairing(storage: Storage): Promise<void> {
  await storage.remove(PAIRING_KEY);
}
