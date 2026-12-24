import { useVirtualizer } from "@tanstack/react-virtual";
import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
import { cn } from "@/lib/utils";

export type VirtualListProps<T> = {
  items: readonly T[];
  /** A stable key for each item, so measured heights follow the item. */
  getKey: (item: T, index: number) => string | number;
  renderItem: (item: T, index: number) => ReactNode;
  /** A first guess at a row's height; rows are measured once drawn. */
  estimateSize?: number;
  /** Keeps the view at the end while new items arrive, unless scrolled up. */
  stickToEnd?: boolean;
  overscan?: number;
  className?: string;
  label?: string;
  /** The height to assume before layout (tests and the first frame). */
  initialHeight?: number;
};

const NEAR_END = 48;

/**
 * Draws only the items in view (#746), for the transcript, trajectory,
 * file tree, search results and file preview. Rows can differ in height.
 */
export function VirtualList<T>({
  items,
  getKey,
  renderItem,
  estimateSize = 32,
  stickToEnd = false,
  overscan = 8,
  className,
  label,
  initialHeight = 600,
}: VirtualListProps<T>) {
  const scroller = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  // oxlint-disable-next-line react/incompatible-library -- the virtualizer keeps its own state
  const virtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => estimateSize,
    getItemKey: (index) => getKey(items[index] as T, index),
    overscan,
    // A row that has no layout yet keeps its estimate.
    measureElement: (element) => element.getBoundingClientRect().height || estimateSize,
    initialRect: { width: 800, height: initialHeight },
  });

  useEffect(() => {
    const element = scroller.current;
    if (!element || !stickToEnd) return;
    const onScroll = () => {
      atEnd.current = element.scrollHeight - element.scrollTop - element.clientHeight < NEAR_END;
    };
    element.addEventListener("scroll", onScroll, { passive: true });
    return () => element.removeEventListener("scroll", onScroll);
  }, [stickToEnd]);

  useLayoutEffect(() => {
    if (stickToEnd && atEnd.current && items.length > 0) {
      virtualizer.scrollToIndex(items.length - 1, { align: "end" });
    }
  }, [items.length, stickToEnd, virtualizer]);

  const rows = virtualizer.getVirtualItems();
  return (
    <div
      ref={scroller}
      className={cn("relative overflow-auto", className)}
      data-slot="virtual-list"
    >
      <ul
        aria-label={label}
        className="relative m-0 w-full list-none p-0"
        style={{ height: virtualizer.getTotalSize() }}
      >
        {rows.map((row) => (
          <li
            key={row.key}
            data-index={row.index}
            ref={virtualizer.measureElement}
            className="absolute top-0 left-0 w-full"
            style={{ transform: `translateY(${row.start}px)` }}
          >
            {renderItem(items[row.index] as T, row.index)}
          </li>
        ))}
      </ul>
    </div>
  );
}
