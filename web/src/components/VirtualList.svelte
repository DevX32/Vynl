<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { onDestroy, untrack } from "svelte";

  let {
    items,
    scrollEl,
    row,
    rowKey,
    estimateRowHeight = 54,
    rowGap = 0,
    overscan = 6,
    smooth = false,
    class: className = "",
  }: {
    items: readonly T[];
    scrollEl: HTMLElement | null;
    row: Snippet<[T, number]>;
    rowKey: (item: T, index: number) => string;
    estimateRowHeight?: number;
    rowGap?: number;
    overscan?: number;
    smooth?: boolean;
    class?: string;
  } = $props();

  let scrollTop = $state(0);
  let viewport = $state(0);
  let rowHeight = $state(untrack(() => estimateRowHeight));
  let rootEl: HTMLDivElement | undefined = $state();

  function read(): void {
    if (!scrollEl) return;
    scrollTop = scrollEl.scrollTop;
    viewport = scrollEl.clientHeight;
  }

  const pitch = $derived(rowHeight + rowGap);

  const totalHeight = $derived(
    items.length === 0 ? 0 : items.length * pitch - rowGap,
  );

  const range = $derived.by(() => {
    const len = items.length;
    if (len === 0) return { start: 0, end: 0 };

    if (viewport <= 0) {
      return { start: 0, end: Math.min(len, overscan * 2) };
    }

    const maxStart = Math.max(0, len - 1);
    const start = Math.min(
      maxStart,
      Math.max(0, Math.floor(scrollTop / pitch) - overscan),
    );
    const end = Math.min(
      len,
      Math.max(start + 1, Math.ceil((scrollTop + viewport) / pitch) + overscan),
    );
    return { start, end };
  });

  const visible = $derived(
    items.slice(range.start, range.end).map((item, i) => ({
      item,
      index: range.start + i,
    })),
  );

  $effect(() => {
    const el = scrollEl;
    if (!el) return;
    read();
    el.addEventListener("scroll", read, { passive: true });
    const ro = new ResizeObserver(read);
    ro.observe(el);
    return () => {
      el.removeEventListener("scroll", read);
      ro.disconnect();
    };
  });

  $effect(() => {
    const el = rootEl;
    if (!el) return;
    const ro = new ResizeObserver(() => read());
    ro.observe(el);
    return () => ro.disconnect();
  });

  let observedFirst: Element | null = null;
  let firstRowRo: ResizeObserver | null = null;

  $effect(() => {
    const first = visible[0] ? (rootEl?.firstElementChild ?? null) : null;
    if (first === observedFirst) return;
    if (!firstRowRo) {
      firstRowRo = new ResizeObserver((entries) => {
        for (const entry of entries) {
          const h = (entry.target as HTMLElement).getBoundingClientRect()
            .height;
          if (h > 0 && Math.abs(h - rowHeight) > 0.5) rowHeight = h;
        }
      });
    }
    if (observedFirst) firstRowRo.unobserve(observedFirst);
    observedFirst = first;
    if (first) firstRowRo.observe(first);
  });

  onDestroy(() => {
    firstRowRo?.disconnect();
    firstRowRo = null;
  });
</script>

<div
  class="vlist {className}"
  class:smooth
  style:height="{totalHeight}px"
  bind:this={rootEl}
>
  {#each visible as entry (rowKey(entry.item, entry.index))}
    <div
      class="vrow"
      data-index={entry.index}
      style:transform="translateY({entry.index * pitch}px)"
    >
      {@render row(entry.item, entry.index)}
    </div>
  {/each}
</div>

<style>
  .vlist {
    position: relative;
    flex-shrink: 0;
    width: 100%;
    contain: layout paint;
  }

  .vlist.smooth {
    transition: height 220ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .vrow {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    box-sizing: border-box;
    contain: layout style paint;
    will-change: transform;
  }

  .vlist.smooth .vrow {
    transition: transform 220ms cubic-bezier(0.22, 1, 0.36, 1);
  }
</style>
