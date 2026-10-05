export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Placed<Item> extends Rect {
  item: Item;
}

/**
 * Squarified treemap (Bruls et al.): tiles `bounds` with rects whose areas are
 * proportional to each item's size, keeping aspect ratios close to square.
 */
export function squarify<Item extends { size: number }>(items: Item[], bounds: Rect): Placed<Item>[] {
  const placed: Placed<Item>[] = [];
  const positive = items.filter((entry) => entry.size > 0);
  const total = positive.reduce((sum, entry) => sum + entry.size, 0);
  if (total <= 0) return placed;

  let { x, y, w, h } = bounds;
  const scale = (w * h) / total;
  const queue = positive
    .map((entry) => ({ area: entry.size * scale, item: entry }))
    .sort((left, right) => right.area - left.area);

  const worst = (rowItems: { area: number }[], side: number): number => {
    if (!rowItems.length) return Infinity;
    const areas = rowItems.map((entry) => entry.area);
    const sum = areas.reduce((acc, area) => acc + area, 0);
    const largest = Math.max(...areas);
    const smallest = Math.min(...areas);
    return Math.max((side * side * largest) / (sum * sum), (sum * sum) / (side * side * smallest));
  };

  const layoutRow = (rowItems: { area: number; item: Item }[]) => {
    const sum = rowItems.reduce((acc, entry) => acc + entry.area, 0);
    if (w >= h) {
      const columnWidth = sum / h;
      let cursor = y;
      for (const entry of rowItems) {
        const tileHeight = entry.area / columnWidth;
        placed.push({ x, y: cursor, w: columnWidth, h: tileHeight, item: entry.item });
        cursor += tileHeight;
      }
      x += columnWidth;
      w -= columnWidth;
    } else {
      const rowHeight = sum / w;
      let cursor = x;
      for (const entry of rowItems) {
        const tileWidth = entry.area / rowHeight;
        placed.push({ x: cursor, y, w: tileWidth, h: rowHeight, item: entry.item });
        cursor += tileWidth;
      }
      y += rowHeight;
      h -= rowHeight;
    }
  };

  let row: { area: number; item: Item }[] = [];
  for (const cell of queue) {
    const side = Math.min(w, h);
    if (!row.length || worst([...row, cell], side) <= worst(row, side)) {
      row.push(cell);
    } else {
      layoutRow(row);
      row = [cell];
    }
  }
  if (row.length) layoutRow(row);
  return placed;
}
