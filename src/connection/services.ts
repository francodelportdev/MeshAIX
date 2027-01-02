export type ServiceKind = "api" | "local";

/** A service with its address already known. */
export interface Service {
  name: string;
  kind: ServiceKind;
  address: string;
  /** Tells whether its documentation says how to choose how much a model thinks. */
  canSetReasoning?: boolean;
}

/** The addresses come from the documentation of each one. `docs/providers.md` has the links. */
export const SERVICES: Service[] = [
  { name: "DeepSeek", kind: "api", address: "https://api.deepseek.com", canSetReasoning: true },
  { name: "OpenAI", kind: "api", address: "https://api.openai.com/v1" },
  { name: "OpenRouter", kind: "api", address: "https://openrouter.ai/api/v1" },
  { name: "Ollama", kind: "local", address: "http://localhost:11434/v1" },
  { name: "LM Studio", kind: "local", address: "http://localhost:1234/v1" },
];

const LOCAL_HOSTS = ["localhost", "127.0.0.1", "[::1]"];

function readAddress(address: string): URL | null {
  try {
    return new URL(address.trim());
  } catch {
    return null;
  }
}

/** Who gets what the app sends. */
export type Destination = { to: "unknown" | "nobody" | "ollama" } | { to: "host"; host: string };

/** Finds out who gets what is sent, to tell the user. */
export function findDestination(address: string, model: string): Destination {
  const url = readAddress(address);
  if (!url?.host) return { to: "unknown" };
  if (!LOCAL_HOSTS.includes(url.hostname)) return { to: "host", host: url.host };
  // Ollama runs these on the internet, through the server of this computer.
  return { to: /[:-]cloud$/i.test(model.trim()) ? "ollama" : "nobody" };
}

/** Tells whether the address is in this computer. */
export function isLocal(address: string): boolean {
  return LOCAL_HOSTS.includes(readAddress(address)?.hostname ?? "");
}

/** Tells whether both addresses are the same server, so they can share a key. */
export function isSameServer(one: string, other: string): boolean {
  const origin = readAddress(one)?.origin;
  return origin !== undefined && origin === readAddress(other)?.origin;
}

/** Tells whether the server of an address takes how much to think. Others could refuse it. */
export function canSetReasoning(address: string): boolean {
  return SERVICES.some((one) => one.canSetReasoning && isSameServer(one.address, address));
}
