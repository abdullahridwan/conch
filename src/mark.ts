// The approved "Resolve" mark: three circles, banded, banded, whole (design canvas).
const BANDS =
  "M-76.00 -35.00H-76.00A35 35 0 0 1 -46.61 -19.00H-105.39A35 35 0 0 1 -76.00 -35.00ZM-110.07 -8.00H-41.93A35 35 0 0 1 -41.93 8.00H-110.07A35 35 0 0 1 -110.07 -8.00ZM-105.39 19.00H-46.61A35 35 0 0 1 -76.00 35.00H-76.00A35 35 0 0 1 -105.39 19.00ZM0.00 -35.00H0.00A35 35 0 0 1 34.57 -5.50H-34.57A35 35 0 0 1 0.00 -35.00ZM-34.57 5.50H34.57A35 35 0 0 1 0.00 35.00H0.00A35 35 0 0 1 -34.57 5.50Z";
const WHOLE = "M41 0a35 35 0 1 1 70 0a35 35 0 1 1 -70 0Z";

/** Full-colour mark: navy bands, red whole circle. */
export function markSvg(width: number, cls = ""): string {
  return `<svg class="${cls}" width="${width}" height="${(width * 72) / 224}" viewBox="-112 -36 224 72" role="img" aria-label="" focusable="false"><path fill="#1B2A4A" d="${BANDS}"/><path fill="#FA3E63" d="${WHOLE}"/></svg>`;
}
