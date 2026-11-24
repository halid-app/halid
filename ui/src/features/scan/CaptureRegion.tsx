import type { Picture } from '../../backend';
import type { Crop } from '../../backend/contract.gen';
import type { Size } from '../../domain/shape';
import { SETTLE_MS, useSettled } from '../../lib/settled';
import { Frame } from '../../ui';

interface CaptureRegionProps {
  /** The part in sight, normalised to the capture, and the device pixels it covers (`inSight`). */
  part: { rect: Crop; px: Size } | null;
  /** The capture as it's drawn, in CSS pixels. */
  size: Size;
  /** Part of the capture from its full resolution (§9.4's `region`). */
  region: (rect: Crop, px: Size) => Picture;
  dataRole: string;
}

/**
 * Part of the capture from its full resolution, where it lies on the capture
 * drawn under it (FR-GEO-10): asked for once the part has stayed put for
 * 150 ms; the drawn capture shows meanwhile. Each part is a new element, so
 * an old picture is never stretched over a new place.
 */
export function CaptureRegion({ part, size, region, dataRole }: CaptureRegionProps) {
  const key = part && `${Object.values(part.rect).join(',')}|${part.px.w}x${part.px.h}`;
  const settled = useSettled(key, SETTLE_MS) === key ? part : null;
  if (!settled) return null;
  const { rect, px } = settled;
  return (
    <Frame
      key={key}
      dataRole={dataRole}
      picture={region(rect, px)}
      width={rect.w * size.w}
      height={rect.h * size.h}
      className="absolute bg-transparent"
      style={{ left: rect.x * size.w, top: rect.y * size.h, outline: 'none' }}
    />
  );
}
