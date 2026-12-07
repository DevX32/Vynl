const KEY = "vynl.sidePanelOpen";

function load(): boolean {
  if (typeof localStorage === "undefined") return false;
  return localStorage.getItem(KEY) === "true";
}

let open = $state(load());

export function getSidePanelOpen(): boolean {
  return open;
}

export function setSidePanelOpen(value: boolean): void {
  open = value;
  try {
    localStorage.setItem(KEY, String(value));
  } catch {}
}

export function toggleSidePanel(): void {
  setSidePanelOpen(!open);
}
