import { describe, expect, it } from "vitest";
import {
  appearanceTheme,
  defaultBaseUrl,
  defaultModel,
  providerLabel,
  themeLabel,
} from "./appearance";

describe("appearance", () => {
  it("maps Highland light and dark", () => {
    expect(appearanceTheme({ theme: "highland", dark_mode: false })).toBe("highland-light");
    expect(appearanceTheme({ theme: "highland", dark_mode: true })).toBe("highland-dark");
  });

  it("keeps Tokyo Night dark", () => {
    expect(appearanceTheme({ theme: "tokyo_night", dark_mode: false })).toBe("tokyo-night");
    expect(themeLabel("tokyo_night", false)).toBe("Tokyo Night");
  });

  it("switches Catppuccin Latte and Mocha", () => {
    expect(appearanceTheme({ theme: "catppuccin", dark_mode: false })).toBe("catppuccin-latte");
    expect(appearanceTheme({ theme: "catppuccin", dark_mode: true })).toBe("catppuccin-mocha");
    expect(themeLabel("catppuccin", false)).toBe("Catppuccin Latte");
    expect(themeLabel("catppuccin", true)).toBe("Catppuccin Mocha");
  });

  it("provides local endpoint and model defaults", () => {
    expect(defaultBaseUrl("ollama")).toBe("http://127.0.0.1:11434");
    expect(defaultBaseUrl("llama_cpp")).toBe("http://127.0.0.1:8080/v1");
    expect(defaultBaseUrl("mistral")).toBe("");
    expect(defaultModel("ollama")).toContain("qwen");
    expect(defaultModel("llama_cpp")).toBe("local-model");
    expect(providerLabel("llama_cpp")).toBe("llama.cpp");
  });
});
