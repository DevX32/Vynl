import { getAllWebviewWindows } from "@tauri-apps/api/webviewWindow";

let _open = $state(false);

export function getMiniOpen(): boolean {
  return _open;
}

export async function syncMiniWindowState(): Promise<void> {
  try {
    const windows = await getAllWebviewWindows();
    const win = windows.find((w) => w.label === "mini");
    _open = win ? await win.isVisible() : false;
  } catch {
  }
}

export async function toggleMiniWindow(): Promise<void> {
  const windows = await getAllWebviewWindows();
  const win = windows.find((w) => w.label === "mini");
  if (!win) return;
  const visible = await win.isVisible();
  if (visible) {
    await win.hide();
    _open = false;
    const main = windows.find((w) => w.label === "main");
    if (main) await main.unminimize();
    return;
  }
  await win.show();
  await win.setFocus();
  _open = true;
  const main = windows.find((w) => w.label === "main");
  if (main && !(await main.isMinimized())) await main.minimize();
}
