export interface CtxItem {
  label: string;
  icon?: typeof import("lucide-svelte").Pencil;
  danger?: boolean;
  disabled?: boolean;
  secondary?: string;
  action: () => void;
}

export type CtxEntry = CtxItem | { type: "separator" } | { label?: string; items: CtxItem[] };
