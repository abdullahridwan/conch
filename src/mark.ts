// The approved "Home" mark: three parallel lines that come in, curl around and settle.
const FULL = "M-92.00 86.00L0.00 86.00A86.00 86.00 0 1 0 -86.00 -0.00L-86.00 10.00 M-92.00 62.00L0.00 62.00A62.00 62.00 0 1 0 -62.00 -0.00L-62.00 10.00 M-92.00 38.00L0.00 38.00A38.00 38.00 0 1 0 -38.00 -0.00L-38.00 10.00";
/** Two thicker lines, for 32 px and below. */
const SMALL = "M-88.00 80.00L0.00 80.00A80.00 80.00 0 1 0 -80.00 -0.00L-80.00 -0.00 M-88.00 40.00L0.00 40.00A40.00 40.00 0 1 0 -40.00 -0.00L-40.00 -0.00";

/** Pink mark, square. With draw, the lines draw themselves in, one after another. */
export function markSvg(size: number, cls = "", draw = false): string {
  const [d, w] = size <= 32 ? [SMALL, 22] : [FULL, 13];
  const lines = d
    .split(" M")
    .map((part, i) => `<path d="${i ? "M" + part : part}" pathLength="1"/>`)
    .join("");
  const classes = [cls, draw ? "draw" : ""].filter(Boolean).join(" ");
  return `<svg class="${classes}" width="${size}" height="${size}" viewBox="-106 -106 212 212" aria-hidden="true" focusable="false"><g fill="none" stroke="#FA3E63" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${lines}</g></svg>`;
}
