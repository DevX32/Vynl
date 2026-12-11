export type ThemeId = "vynl" | "espresso" | "custom";

interface ThemeColors {
  bg: string;
  bgRaise: string;
  surface: string;
  text: string;
  dim: string;
  faint: string;
  line: string;
  lineStrong: string;
  green: string;
  red: string;
  redBg: string;
  amber: string;
  vynl: string;
  scrollbar: string;
  scrollbarHover: string;
  placeholderGlow: string;
}

export interface Theme {
  id: ThemeId;
  name: string;
  colors: ThemeColors;
}

export const THEME_STORAGE_KEY = "vynl.theme";
const THEME_SOLID_STORAGE_KEY = "vynl.themeBgSolid";
const THEME_BG_IMAGE_KEY = "vynl.themeBgImage";
const THEME_BG_BLUR_KEY = "vynl.themeBgBlur";
const THEME_BG_DIM_KEY = "vynl.themeBgDim";
const THEME_BG_DYNAMIC_KEY = "vynl.themeBgDynamic";
const DEFAULT_CUSTOM_BG = "https://i.postimg.cc/0j6xTkP3/helloworld.jpg";
export const DEFAULT_THEME: ThemeId = "vynl";

export function getThemeBgImage(): string {
  try {
    return localStorage.getItem(THEME_BG_IMAGE_KEY) ?? "";
  } catch {
    return "";
  }
}

export function setThemeBgImage(value: string): boolean {
  try {
    if (value) localStorage.setItem(THEME_BG_IMAGE_KEY, value);
    else localStorage.removeItem(THEME_BG_IMAGE_KEY);
    return true;
  } catch {
    return false;
  }
}

export function getThemeBgBlur(): number {
  try {
    const raw = localStorage.getItem(THEME_BG_BLUR_KEY);
    const n = Number(raw ?? "10");
    return Number.isFinite(n) ? Math.min(40, Math.max(0, n)) : 10;
  } catch {
    return 10;
  }
}

export function setThemeBgBlur(value: number): void {
  try {
    localStorage.setItem(THEME_BG_BLUR_KEY, String(Math.min(40, Math.max(0, value))));
  } catch {}
}

export function getThemeBgDim(): number {
  try {
    const raw = localStorage.getItem(THEME_BG_DIM_KEY);
    if (raw === null) return 50;
    const n = Number(raw);
    return Number.isFinite(n) ? Math.min(85, Math.max(0, n)) : 50;
  } catch {
    return 50;
  }
}

export function setThemeBgDim(value: number): void {
  try {
    localStorage.setItem(THEME_BG_DIM_KEY, String(Math.min(85, Math.max(0, value))));
  } catch {}
}

export function getThemeBgDynamic(): boolean {
  try {
    return localStorage.getItem(THEME_BG_DYNAMIC_KEY) === "1";
  } catch {
    return false;
  }
}

export function setThemeBgDynamic(value: boolean): void {
  try {
    localStorage.setItem(THEME_BG_DYNAMIC_KEY, value ? "1" : "0");
  } catch {}
}

export const THEMES: readonly Theme[] = [
  {
    id: "vynl",
    name: "Vynl",
    colors: {
      bg: "#0e0e10",
      bgRaise: "#151519",
      surface: "#131317",
      text: "#cad3f5",
      dim: "#a5adcb",
      faint: "#8087a2",
      line: "rgba(202, 211, 245, 0.03)",
      lineStrong: "rgba(202, 211, 245, 0.07)",
      green: "#8fd694",
      red: "#ff6b61",
      redBg: "rgba(255, 107, 97, 0.5)",
      amber: "#d9a15c",
      vynl: "#14141c",
      scrollbar: "rgba(202, 211, 245, 0.12)",
      scrollbarHover: "rgba(202, 211, 245, 0.22)",
      placeholderGlow: "rgba(134, 133, 239, 0.08)",
    },
  },
  {
    id: "espresso",
    name: "Espresso",
    colors: {
      bg: "rgba(0, 0, 0, 0.76)",
      bgRaise: "rgba(18, 18, 18, 0.88)",
      surface: "rgba(9, 9, 9, 0.86)",
      text: "#cad3f5",
      dim: "#a5adcb",
      faint: "#8087a2",
      line: "rgba(202, 211, 245, 0.04)",
      lineStrong: "rgba(202, 211, 245, 0.09)",
      green: "#a6da95",
      red: "#ed8796",
      redBg: "rgba(237, 135, 150, 0.45)",
      amber: "#eed49f",
      vynl: "#050505",
      scrollbar: "rgba(202, 211, 245, 0.14)",
      scrollbarHover: "rgba(202, 211, 245, 0.24)",
      placeholderGlow: "rgba(134, 133, 239, 0.09)",
    },
  },
  {
    id: "custom",
    name: "Custom",
    colors: {
      bg: "rgba(10, 10, 12, 0.72)",
      bgRaise: "rgba(20, 20, 24, 0.82)",
      surface: "rgba(14, 14, 18, 0.8)",
      text: "#cad3f5",
      dim: "#a5adcb",
      faint: "#8087a2",
      line: "rgba(202, 211, 245, 0.05)",
      lineStrong: "rgba(202, 211, 245, 0.1)",
      green: "#8fd694",
      red: "#ff6b61",
      redBg: "rgba(255, 107, 97, 0.45)",
      amber: "#d9a15c",
      vynl: "#0a0a10",
      scrollbar: "rgba(202, 211, 245, 0.16)",
      scrollbarHover: "rgba(202, 211, 245, 0.26)",
      placeholderGlow: "rgba(134, 133, 239, 0.1)",
    },
  },
] as const;

const THEME_BY_ID = new Map<string, Theme>(THEMES.map((theme) => [theme.id, theme] as const));

const CSS_VARS: Record<keyof ThemeColors, string> = {
  bg: "--bg",
  bgRaise: "--bg-raise",
  surface: "--surface",
  text: "--text",
  dim: "--dim",
  faint: "--faint",
  line: "--line",
  lineStrong: "--line-strong",
  green: "--green",
  red: "--red",
  redBg: "--red-bg",
  amber: "--amber",
  vynl: "--vynl",
  scrollbar: "--scrollbar",
  scrollbarHover: "--scrollbar-hover",
  placeholderGlow: "--placeholder-glow",
};

const CSS_VAR_ENTRIES = Object.entries(CSS_VARS) as [keyof ThemeColors, string][];

function solidColor(color: string): string {
  const match = color.match(/^rgba?\(([^)]+)\)$/i);
  if (!match) return color;
  const [r, g, b] = match[1].split(",").map((part) => part.trim());
  return `rgb(${r}, ${g}, ${b})`;
}

export function isThemeId(value: string | null | undefined): value is ThemeId {
  return typeof value === "string" && THEME_BY_ID.has(value);
}

function getTheme(id: string | null | undefined): Theme {
  return (isThemeId(id) ? THEME_BY_ID.get(id) : undefined) ?? THEMES[0];
}

let _dynamicCover = "";
let _lastBg = "";

export function setDynamicBgCover(cover: string): void {
  if (cover === _dynamicCover) return;
  _dynamicCover = cover;
  const id = (document.documentElement.dataset.theme as ThemeId | undefined) ?? DEFAULT_THEME;
  if (id === "custom" && getThemeBgDynamic()) applyBgImage("custom");
}

export function applyBgImage(themeId: ThemeId, override?: string): void {
  const isMini = typeof window !== "undefined" && window.location.hash.startsWith("#mini");
  const dynamic = getThemeBgDynamic() && _dynamicCover;
  const base = override ?? (dynamic ? _dynamicCover : (getThemeBgImage() || DEFAULT_CUSTOM_BG));
  const img = !isMini && themeId === "custom" ? base : "";
  const blur = !isMini && themeId === "custom" ? getThemeBgBlur() : 0;
  const dim = !isMini && themeId === "custom" ? getThemeBgDim() : 50;
  const key = `${img}|${blur}|${dim}`;
  if (key === _lastBg) return;
  _lastBg = key;
  const root = document.documentElement;
  const body = document.body;
  root.style.setProperty("--app-bg-blur", `${blur}px`);
  root.style.setProperty("--app-bg-dim", `${dim / 100}`);
  if (img) {
    root.style.setProperty("--app-bg-image", `url("${img.replace(/"/g, '\\"')}")`);
    body.classList.add("has-custom-bg");
  } else {
    root.style.setProperty("--app-bg-image", "none");
    body.classList.remove("has-custom-bg");
  }
}

export function applyTheme(id: string | null | undefined, persist = true): ThemeId {
  const theme = getTheme(id);
  const root = document.documentElement;
  root.dataset.theme = theme.id;
  root.style.colorScheme = "dark";

  for (const [key, varName] of CSS_VAR_ENTRIES) {
    root.style.setProperty(varName, theme.colors[key]);
  }

  root.style.setProperty("--bg-solid", solidColor(theme.colors.bg));
  root.style.setProperty("--bg-raise-solid", solidColor(theme.colors.bgRaise));
  root.style.setProperty("--surface-solid", solidColor(theme.colors.surface));

  root.style.setProperty(
    "--placeholder-gradient",
    `repeating-radial-gradient(circle at 50% 50%, var(--bg-raise) 0 2px, var(--bg) 2px 4px)`,
  );

  try {
    localStorage.setItem(THEME_SOLID_STORAGE_KEY, solidColor(theme.colors.bg));
  } catch {}

  if (persist && typeof localStorage !== "undefined" && !window.location.hash.startsWith("#mini")) {
    localStorage.setItem(THEME_STORAGE_KEY, theme.id);
  }

  applyBgImage(theme.id);
  return theme.id;
}

export function refreshThemeBgImage(): void {
  const id = (document.documentElement.dataset.theme as ThemeId | undefined) ?? DEFAULT_THEME;
  applyBgImage(getTheme(id).id);
}

export function applyStoredTheme(): void {
  if (typeof localStorage === "undefined") return;
  applyTheme(localStorage.getItem(THEME_STORAGE_KEY), false);
}
