import { lazy, Suspense, useState } from 'react';
import type { ComplianceResult, DesignView } from '../../lib/api';
import { cn, formatCurrency, formatNumber } from '../../lib/utils';
import { DrawingView } from './DrawingView';

// Three.js is large; load it only when the 3D tab is opened.
const ModelView = lazy(() => import('./ModelView').then((m) => ({ default: m.ModelView })));

export type ViewerTab = 'section' | 'plan' | '3d' | 'cost' | 'checks';

const TABS: { id: ViewerTab; label: string }[] = [
  { id: 'section', label: 'Section' },
  { id: 'plan', label: 'Plan' },
  { id: '3d', label: '3D model' },
  { id: 'cost', label: 'Quantities and cost' },
  { id: 'checks', label: 'Compliance' },
];

const SEVERITY_STYLE = {
  pass: 'bg-green-100 text-green-700',
  warning: 'bg-yellow-100 text-yellow-800',
  fail: 'bg-red-100 text-red-700',
};

const QUANTITY_LABELS: Record<string, [string, string]> = {
  concrete_m3: ['Concrete', 'm³'],
  reinforcement_kg: ['Reinforcing steel', 'kg'],
  formwork_m2: ['Formwork', 'm²'],
  excavation_m3: ['Excavation', 'm³'],
  drainage_aggregate_m3: ['Drainage aggregate', 'm³'],
  gabion_fill_m3: ['Gabion fill', 'm³'],
  pavement_aggregate_m3: ['Pavement basecourse and subbase', 'm³'],
  asphalt_m3: ['Asphalt', 'm³'],
  pipe_m: ['Pipe', 'm'],
  manholes: ['Manholes', 'each'],
  grassing_m2: ['Topsoil and grass', 'm²'],
};

export function ComplianceBadge({ result }: { result: ComplianceResult }) {
  const text = result.overall === 'pass' ? 'Passes checks' : result.overall === 'warning' ? 'Warnings' : 'Fails checks';
  return (
    <span className={cn('px-2 py-0.5 text-xs font-medium rounded-full', SEVERITY_STYLE[result.overall])}>{text}</span>
  );
}

interface Props {
  design: DesignView;
  /** Name used in the accessible descriptions, e.g. "Robust retaining wall". */
  name: string;
  defaultTab?: ViewerTab;
  /** Which tabs to offer. All by default. */
  tabs?: ViewerTab[];
}

export function DesignViewer({ design, name, defaultTab = 'section', tabs }: Props) {
  const available = TABS.filter((t) => !tabs || tabs.includes(t.id));
  const [tab, setTab] = useState<ViewerTab>(available.some((t) => t.id === defaultTab) ? defaultTab : available[0].id);
  const { geometry } = design;

  return (
    <div className="space-y-3">
      <div role="tablist" aria-label="Design views" className="flex flex-wrap gap-1 border-b border-gray-200">
        {available.map((t) => (
          <button
            key={t.id}
            role="tab"
            id={`tab-${t.id}`}
            aria-selected={tab === t.id}
            aria-controls="design-panel"
            type="button"
            onClick={() => setTab(t.id)}
            className={cn(
              'px-3 py-2 text-sm font-medium -mb-px border-b-2',
              tab === t.id ? 'border-blue-600 text-blue-700' : 'border-transparent text-gray-600 hover:text-gray-900',
            )}
          >
            {t.label}
          </button>
        ))}
      </div>

      <div role="tabpanel" id="design-panel" aria-labelledby={`tab-${tab}`}>
        {tab === 'section' && (
          <DrawingView
            shapes={geometry.section2d}
            bounds={geometry.section_bounds}
            title={`Cross-section of ${name}. Dimensions are in metres.`}
          />
        )}
        {tab === 'plan' && (
          <DrawingView
            shapes={geometry.plan2d}
            bounds={geometry.plan_bounds}
            title={`Plan view of ${name}. Dimensions are in metres.`}
          />
        )}
        {tab === '3d' && (
          <Suspense fallback={<p className="text-sm text-gray-500 py-8 text-center">Loading 3D viewer…</p>}>
            <ModelView solids={geometry.model3d} title={`3D model of ${name}`} />
          </Suspense>
        )}
        {tab === 'cost' && <CostPanel design={design} />}
        {tab === 'checks' && <ChecksPanel design={design} />}
      </div>
    </div>
  );
}

function CostPanel({ design }: { design: DesignView }) {
  const quantities = Object.entries(design.quantities ?? {}).filter(([, v]) => v > 0);
  const lines = design.cost_breakdown ?? [];
  const total = lines.reduce((sum, l) => sum + l.amount, 0);
  if (quantities.length === 0 && lines.length === 0) {
    return <p className="text-sm text-gray-500">No quantities were saved with this design.</p>;
  }
  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
      <div>
        <h3 className="text-sm font-semibold text-gray-800 mb-2">Quantities</h3>
        <table className="w-full text-sm">
          <tbody className="divide-y divide-gray-100">
            {quantities.map(([key, value]) => {
              const [label, unit] = QUANTITY_LABELS[key] ?? [key, ''];
              return (
                <tr key={key}>
                  <th scope="row" className="py-1.5 text-left font-normal text-gray-600">{label}</th>
                  <td className="py-1.5 text-right">{formatNumber(value, 2)} {unit}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <div>
        <h3 className="text-sm font-semibold text-gray-800 mb-2">Cost (indicative)</h3>
        <table className="w-full text-sm">
          <thead className="text-gray-500">
            <tr>
              <th scope="col" className="text-left font-medium pb-1">Item</th>
              <th scope="col" className="text-right font-medium pb-1">Qty</th>
              <th scope="col" className="text-right font-medium pb-1">Rate</th>
              <th scope="col" className="text-right font-medium pb-1">Amount</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-gray-100">
            {lines.map((l) => (
              <tr key={l.item}>
                <td className="py-1.5">{l.item}</td>
                <td className="py-1.5 text-right">{formatNumber(l.quantity, 2)} {l.unit}</td>
                <td className="py-1.5 text-right">{formatCurrency(l.rate)}</td>
                <td className="py-1.5 text-right">{formatCurrency(l.amount, { decimals: 0 })}</td>
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr className="font-semibold">
              <td colSpan={3} className="pt-2">Total</td>
              <td className="pt-2 text-right">{formatCurrency(total, { decimals: 0 })}</td>
            </tr>
          </tfoot>
        </table>
      </div>
    </div>
  );
}

function ChecksPanel({ design }: { design: DesignView }) {
  const { compliance, analysis, assumptions } = design;
  return (
    <div className="space-y-5">
      {compliance ? (
        <div>
          <h3 className="text-sm font-semibold text-gray-800 mb-2">
            AS/NZS checks: {compliance.passed} of {compliance.total_checks} pass
          </h3>
          <ul className="space-y-2">
            {compliance.results.map((c) => (
              <li key={c.code} className="flex gap-3 text-sm">
                <span className={cn('shrink-0 h-6 px-2 rounded-full text-xs font-medium inline-flex items-center', SEVERITY_STYLE[c.severity])}>
                  {c.severity}
                </span>
                <span>
                  <span className="font-medium text-gray-900">{c.name}</span>{' '}
                  <span className="text-gray-500">({c.standard})</span>
                  <br />
                  <span className="text-gray-600">{c.message}</span>
                </span>
              </li>
            ))}
          </ul>
        </div>
      ) : (
        <p className="text-sm text-gray-500">No compliance results were saved with this design.</p>
      )}
      {analysis && (
        <div>
          <h3 className="text-sm font-semibold text-gray-800 mb-1">Analysis</h3>
          <dl className="grid grid-cols-1 sm:grid-cols-2 gap-x-6 gap-y-1 text-sm">
            {Object.entries(analysis).map(([key, value]) => (
              <div key={key} className="flex justify-between gap-3 border-b border-gray-100 py-1">
                <dt className="text-gray-600">{key.replace(/_/g, ' ')}</dt>
                <dd className="text-gray-900 text-right">{String(value)}</dd>
              </div>
            ))}
          </dl>
        </div>
      )}
      {assumptions && assumptions.length > 0 && (
        <div>
          <h3 className="text-sm font-semibold text-gray-800 mb-1">Assumptions</h3>
          <ul className="list-disc list-inside text-sm text-gray-600 space-y-0.5">
            {assumptions.map((a) => <li key={a}>{a}</li>)}
          </ul>
        </div>
      )}
    </div>
  );
}
