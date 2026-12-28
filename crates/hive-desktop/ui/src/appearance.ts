import type { Provider, Settings, Theme } from "./types";

export type AppearanceTheme =
  | "highland-light"
  | "highland-dark"
  | "tokyo-night"
  | "catppuccin-latte"
  | "catppuccin-mocha";

export function appearanceTheme(settings: Pick<Settings, "theme" | "dark_mode">): AppearanceTheme {
  if (settings.theme === "tokyo_night") {
    return "tokyo-night";
  }
  if (settings.theme === "catppuccin") {
    return settings.dark_mode ? "catppuccin-mocha" : "catppuccin-latte";
  }
  return settings.dark_mode ? "highland-dark" : "highland-light";
}

export function providerLabel(provider: Provider): string {
  switch (provider) {
    case "ollama":
      return "Ollama";
    case "llama_cpp":
      return "llama.cpp";
    case "mistral":
      return "Mistral cloud";
  }
}

export function themeLabel(theme: Theme, darkMode: boolean): string {
  if (theme === "tokyo_night") {
    return "Tokyo Night";
  }
  if (theme === "catppuccin") {
    return darkMode ? "Catppuccin Mocha" : "Catppuccin Latte";
  }
  return darkMode ? "Highland Dark" : "Highland Light";
}

export function defaultBaseUrl(provider: Provider): string {
  switch (provider) {
    case "ollama":
      return "http://127.0.0.1:11434";
    case "llama_cpp":
      return "http://127.0.0.1:8080/v1";
    case "mistral":
      return "";
  }
}

export function defaultModel(provider: Provider): string {
  switch (provider) {
    case "ollama":
      return "qwen2.5-coder:7b";
    case "llama_cpp":
      return "local-model";
    case "mistral":
      return "mistral-large-latest";
  }
}
