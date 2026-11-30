import { useId } from 'react';
import type { Bounds, Pt, Shape } from '../../lib/api';

const FILL: Record<string, { fill: string; stroke: string; opacity?: number }> = {
  concrete: { fill: '#cbd5e1', stroke: '#334155' },
  gabion: { fill: '#d6d3d1', stroke: '#44403c' },
  soil: { fill: '#e7d8b8', stroke: '#a8905c', opacity: 0.7 },
  aggregate: { fill: '#bfdbfe', stroke: '#3b82f6' },
  asphalt: { fill: '#64748b', stroke: '#1e293b' },
  void: { fill: '#ffffff', stroke: '#334155' },
};

interface Props {
  shapes: Shape[];
  bounds: Bounds;
  /** Accessible description of what the drawing shows, e.g. "Cross-section of the retaining wall". */
  title: string;
}

/** Draws a generated section or plan. World coordinates are metres with y up; SVG has y down. */
export function DrawingView({ shapes, bounds, title }: Props) {
  const titleId = useId();
  const margin = 1.6;
  const x0 = bounds.min[0] - margin;
  const x1 = bounds.max[0] + margin;
  const y0 = bounds.min[1] - margin;
  const y1 = bounds.max[1] + margin;
  const width = Math.max(x1 - x0, 1);
  const height = Math.max(y1 - y0, 1);
  const font = Math.max(width, height) / 48;

  // World (x, y up) to SVG (x, y down).
  const P = ([x, y]: Pt): string => `${x},${-y}`;

  return (
    <svg
      role="img"
      aria-labelledby={titleId}
      viewBox={`${x0} ${-y1} ${width} ${height}`}
      className="w-full h-auto max-h-[60vh] bg-white border border-gray-200 rounded-lg"
      preserveAspectRatio="xMidYMid meet"
    >
      <title id={titleId}>{title}</title>
      {shapes.map((s, i) => {
        if (s.kind === 'polygon') {
          const style = FILL[s.material] ?? FILL.concrete;
          return (
            <polygon
              key={i}
              points={s.points.map(P).join(' ')}
              fill={style.fill}
              fillOpacity={style.opacity ?? 1}
              stroke={style.stroke}
              strokeWidth={1.4}
              vectorEffect="non-scaling-stroke"
            >
              {s.label && <title>{s.label}</title>}
            </polygon>
          );
        }
        if (s.kind === 'line') {
          const dash = s.style === 'hidden' ? '5 4' : s.style === 'ground' ? '' : '2 2';
          return (
            <line
              key={i}
              x1={s.from[0]}
              y1={-s.from[1]}
              x2={s.to[0]}
              y2={-s.to[1]}
              stroke={s.style === 'ground' ? '#15803d' : '#64748b'}
              strokeWidth={s.style === 'ground' ? 2 : 1}
              strokeDasharray={dash}
              vectorEffect="non-scaling-stroke"
            />
          );
        }
        if (s.kind === 'dimension') {
          return <Dimension key={i} shape={s} font={font} />;
        }
        return (
          <text
            key={i}
            x={s.at[0]}
            y={-s.at[1]}
            fontSize={font}
            textAnchor="middle"
            fill="#0f172a"
            stroke="#fff"
            strokeWidth={font / 6}
            paintOrder="stroke"
          >
            {s.text}
          </text>
        );
      })}
    </svg>
  );
}

function Dimension({ shape, font }: { shape: Extract<Shape, { kind: 'dimension' }>; font: number }) {
  const [ax, ay] = shape.from;
  const [bx, by] = shape.to;
  const mx = (ax + bx) / 2;
  const my = (ay + by) / 2;
  const vertical = Math.abs(bx - ax) < Math.abs(by - ay);
  const tick = font * 0.6;
  const stroke = '#b91c1c';

  return (
    <g stroke={stroke} strokeWidth={1} vectorEffect="non-scaling-stroke" fill="none">
      <line x1={ax} y1={-ay} x2={bx} y2={-by} vectorEffect="non-scaling-stroke" />
      {vertical ? (
        <>
          <line x1={ax - tick} y1={-ay} x2={ax + tick} y2={-ay} vectorEffect="non-scaling-stroke" />
          <line x1={bx - tick} y1={-by} x2={bx + tick} y2={-by} vectorEffect="non-scaling-stroke" />
        </>
      ) : (
        <>
          <line x1={ax} y1={-ay - tick} x2={ax} y2={-ay + tick} vectorEffect="non-scaling-stroke" />
          <line x1={bx} y1={-by - tick} x2={bx} y2={-by + tick} vectorEffect="non-scaling-stroke" />
        </>
      )}
      <text
        x={vertical ? mx + font * 0.4 : mx}
        y={vertical ? -my : -my - font * 0.5}
        fontSize={font}
        textAnchor={vertical ? 'start' : 'middle'}
        fill={stroke}
        stroke="#fff"
        strokeWidth={font / 6}
        paintOrder="stroke"
        dominantBaseline="middle"
      >
        {shape.text}
      </text>
    </g>
  );
}
