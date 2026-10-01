import { cn } from '../../lib/cn';

interface SprocketBandProps {
  /** Distance between perforations in px: 8 per frame on 35mm. */
  pitch: number;
  height?: number;
  /** Perforation height. */
  holeHeight?: number;
  colour?: string;
  /** Paint the film base behind the holes (strips drawn without a base container). */
  base?: boolean;
  offset?: number;
  className?: string;
}

/** 35mm perforations: 42% duty along the band (handoff: library strip). */
export function SprocketBand({
  pitch,
  height = 13,
  holeHeight = 6,
  colour = 'var(--color-film-perforation)',
  base = false,
  offset = 2,
  className,
}: SprocketBandProps) {
  return (
    <div
      data-component="SprocketBand"
      aria-hidden
      className={cn(base && 'bg-film-base', className)}
      style={{
        height,
        backgroundImage: `linear-gradient(90deg, ${colour} 0 42%, transparent 42% 100%)`,
        backgroundSize: `${pitch.toFixed(2)}px ${holeHeight}px`,
        backgroundRepeat: 'repeat-x',
        backgroundPosition: `${offset}px center`,
      }}
    />
  );
}
