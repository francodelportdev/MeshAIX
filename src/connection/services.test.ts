import { describe, expect, it } from "vitest";
import { findDestination, isSameServer, SERVICES } from "./services";

describe("services", () => {
  it("knows that only a local model keeps everything in this computer", () => {
    for (const { kind, address } of SERVICES) {
      expect(findDestination(address, "model").to).toBe(kind === "local" ? "nobody" : "host");
    }
    expect(findDestination("http://127.0.0.1:1/v1", "m").to).toBe("nobody");
    expect(findDestination("http://[::1]:1/v1", "m").to).toBe("nobody");
    expect(findDestination("https://localhost.evil.com/v1", "m")).toEqual({
      to: "host",
      host: "localhost.evil.com",
    });
  });

  it("knows that the cloud models of Ollama leave this computer", () => {
    const { address } = SERVICES.find(({ name }) => name === "Ollama")!;
    for (const model of ["kimi-k2.6:cloud", "gpt-oss:120b-cloud", " a:CLOUD "]) {
      expect(findDestination(address, model).to, model).toBe("ollama");
    }
    expect(findDestination(address, "cloudy:7b").to).toBe("nobody");
  });

  it("does not say who gets it until there is an address", () => {
    for (const address of ["", "nonsense", "https://"]) {
      expect(findDestination(address, "m").to, address).toBe("unknown");
    }
  });

  it("tells whether two addresses share a key", () => {
    expect(isSameServer("https://a.com/v1", "https://a.com/v2/")).toBe(true);
    expect(isSameServer("https://a.com", "https://a.com:8443")).toBe(false);
    expect(isSameServer("https://a.com", "http://a.com")).toBe(false);
    expect(isSameServer("nonsense", "nonsense")).toBe(false);
  });
});
