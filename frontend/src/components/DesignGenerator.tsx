import { useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { Button, Input } from './ui';
import { ProjectPicker } from './pickers';
import { ComplianceBadge, DesignViewer } from './design/DesignViewer';
import {
  api,
  type DesignParameter,
  type DesignTemplate,
  type GeneratedAlternative,
  type GenerationResult,
} from '../lib/api';
import { cn, formatCurrency, formatNumber } from '../lib/utils';

type Values = Record<string, string | boolean>;

function errorText(e: unknown, fallback: string): string {
  const detail = (e as { response?: { data?: { detail?: unknown } } })?.response?.data?.detail;
  if (typeof detail === 'string') return detail;
  if (Array.isArray(detail) && detail[0]?.msg) return String(detail[0].msg);
  return fallback;
}

function defaults(template: DesignTemplate): Values {
  const out: Values = {};
  for (const p of template.parameters) {
    out[p.id] = typeof p.value === 'boolean' ? p.value : String(p.value);
  }
  return out;
}

/** Form values to the request body: numbers as numbers, blanks fall back to the default. */
function toParameters(template: DesignTemplate, values: Values): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const p of template.parameters) {
    const raw = values[p.id];
    if (p.type === 'number') {
      const n = parseFloat(String(raw));
      out[p.id] = Number.isFinite(n) ? n : p.value;
    } else {
      out[p.id] = raw;
    }
  }
  return out;
}

export default function DesignGenerator() {
  const [search] = useSearchParams();
  const templatesQuery = useQuery({
    queryKey: ['design-templates'],
    queryFn: () => api.getDesignTemplates(),
    staleTime: Infinity,
  });
  const templates = templatesQuery.data ?? [];

  const [chosenId, setChosenId] = useState<string | null>(null);
  const wanted = chosenId ?? search.get('template');
  const template = templates.find((t) => t.id === wanted) ?? templates[0];

  const [edits, setEdits] = useState<Record<string, Values>>({});
  const values: Values = template ? { ...defaults(template), ...edits[template.id] } : {};

  const [result, setResult] = useState<GenerationResult | null>(null);
  // The inputs that produced `result`. The server generates again from these to check the design.
  const [generationInputs, setGenerationInputs] = useState<Record<string, unknown> | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [generating, setGenerating] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [projectId, setProjectId] = useState<string | null>(search.get('project'));
  const [designName, setDesignName] = useState('');
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState<{ projectId: string; name: string } | null>(null);

  const selected = result?.alternatives.find((a) => a.id === selectedId) ?? null;

  function setValue(id: string, value: string | boolean) {
    if (!template) return;
    setEdits((e) => ({ ...e, [template.id]: { ...e[template.id], [id]: value } }));
  }

  function chooseTemplate(id: string) {
    setChosenId(id);
    setResult(null);
    setGenerationInputs(null);
    setSelectedId(null);
    setSaved(null);
    setError(null);
  }

  async function generate() {
    if (!template) return;
    setGenerating(true);
    setError(null);
    setSaved(null);
    try {
      const inputs = toParameters(template, values);
      const r = await api.generateDesign(template.id, inputs);
      setResult(r);
      setGenerationInputs(inputs);
      const pick = r.alternatives.find((a) => a.recommended) ?? r.alternatives[0];
      setSelectedId(pick?.id ?? null);
      setDesignName(`${template.name} (${pick?.name ?? ''})`);
    } catch (e) {
      setResult(null);
      setGenerationInputs(null);
      setError(errorText(e, 'Could not generate the design.'));
    } finally {
      setGenerating(false);
    }
  }

  async function save() {
    if (!result || !selected || !template) return;
    if (!projectId) {
      setError('Choose a project to save the design to.');
      return;
    }
    if (!designName.trim()) {
      setError('Give the design a name.');
      return;
    }
    setSaving(true);
    setError(null);
    try {
      const design = await api.createProjectDesign(projectId, {
        name: designName.trim(),
        type: template.id,
        parameters: selected.parameters,
        status: 'draft',
        cost_estimate: selected.cost_estimate,
        structural_rating: selected.structural_rating ?? undefined,
        drawing_data: {
          generated: true,
          template: template.id,
          variant: selected.variant,
          geometry: selected.geometry,
          quantities: selected.quantities,
          cost_breakdown: selected.cost_breakdown,
          carbon_kg: selected.carbon_kg,
          compliance: selected.compliance,
          analysis: selected.analysis,
          assumptions: result.assumptions,
          generation_inputs: generationInputs,
        },
      });
      // Keep every option on the design so they can be compared later.
      for (const alt of result.alternatives) {
        await api.createDesignAlternative(projectId, design.id, {
          name: alt.name,
          variant: alt.variant,
          parameters: alt.parameters,
          cost_estimate: alt.cost_estimate,
          structural_rating: alt.structural_rating ?? undefined,
          carbon_kg: alt.carbon_kg,
          compliance_status: alt.compliance?.overall,
        });
      }
      setSaved({ projectId, name: designName.trim() });
    } catch (e) {
      setError(errorText(e, 'Could not save the design.'));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold text-gray-900">Design generator</h1>
        <p className="text-gray-500 mt-1">
          Enter the basics and get three sized options, each with a drawing, a 3D model, quantities, cost and
          AS/NZS checks.
        </p>
      </div>

      <div role="note" className="bg-amber-50 border border-amber-200 text-amber-900 px-4 py-3 rounded-md text-sm">
        Preliminary sizing for comparing options. It is not a structural design: a chartered engineer must design
        and sign off the structure before construction.
      </div>

      {templatesQuery.isLoading && <p className="text-gray-500">Loading templates…</p>}
      {templatesQuery.isError && (
        <p className="text-red-700 text-sm">Could not load the design templates.</p>
      )}

      {template && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
          <div className="lg:col-span-4 space-y-4">
            <div className="bg-white border border-gray-200 rounded-lg p-4">
              <h2 className="text-sm font-semibold text-gray-700 mb-2">Design type</h2>
              <div className="space-y-1">
                {templates.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    onClick={() => chooseTemplate(t.id)}
                    aria-pressed={t.id === template.id}
                    className={cn(
                      'w-full text-left px-3 py-2 rounded-md text-sm border',
                      t.id === template.id
                        ? 'bg-blue-50 border-blue-500 text-blue-900'
                        : 'border-transparent hover:bg-gray-50 text-gray-700',
                    )}
                  >
                    <span className="font-medium">{t.name}</span>
                    <span className="block text-xs text-gray-500">{t.standard}</span>
                  </button>
                ))}
              </div>
            </div>

            <div className="bg-white border border-gray-200 rounded-lg p-4 space-y-3">
              <h2 className="text-sm font-semibold text-gray-700">Parameters</h2>
              {template.parameters.map((p) => (
                <ParameterField key={p.id} param={p} value={values[p.id]} onChange={(v) => setValue(p.id, v)} />
              ))}
              <Button variant="primary" className="w-full" onClick={generate} isLoading={generating}>
                Generate options
              </Button>
            </div>
          </div>

          <div className="lg:col-span-8 space-y-6">
            {error && (
              <div role="alert" className="bg-red-50 border border-red-200 text-red-700 px-4 py-3 rounded-md text-sm">
                {error}
              </div>
            )}

            {!result && !generating && (
              <div className="bg-white border border-dashed border-gray-300 rounded-lg p-12 text-center text-gray-500">
                Set the parameters and choose “Generate options”.
              </div>
            )}

            {result && (
              <>
                {result.no_compliant_alternative && (
                  <div role="alert" className="bg-red-50 border border-red-200 text-red-800 px-4 py-3 rounded-md text-sm">
                    None of these options passes every check, so none is recommended. Look at the failing checks
                    on the Compliance tab, then change the inputs or ask an engineer about a different
                    structure (for example a shear key, ground improvement or a different wall type).
                  </div>
                )}

                <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                  {result.alternatives.map((alt) => (
                    <AlternativeCard
                      key={alt.id}
                      alt={alt}
                      selected={alt.id === selectedId}
                      onSelect={() => {
                        setSelectedId(alt.id);
                        setDesignName(`${template.name} (${alt.name})`);
                      }}
                    />
                  ))}
                </div>

                <ComparisonTable alternatives={result.alternatives} selectedId={selectedId} />

                {selected && (
                  <div className="bg-white border border-gray-200 rounded-lg p-4 space-y-4">
                    <h2 className="text-lg font-semibold text-gray-900">{selected.name} option</h2>
                    <DesignViewer
                      key={`${template.id}-${selected.id}`}
                      design={{ ...selected, assumptions: result.assumptions }}
                      name={`${selected.name.toLowerCase()} ${template.name.toLowerCase()}`}
                    />
                  </div>
                )}

                {selected && (
                  <div className="bg-white border border-gray-200 rounded-lg p-4 space-y-3">
                    <h2 className="text-sm font-semibold text-gray-700">Save to a project</h2>
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                      <ProjectPicker value={projectId} onChange={setProjectId} />
                      <Input label="Design name" value={designName} onChange={(e) => setDesignName(e.target.value)} />
                    </div>
                    <Button variant="primary" onClick={save} isLoading={saving}>
                      Save the {selected.name.toLowerCase()} option
                    </Button>
                    {saved && (
                      <p role="status" className="text-sm text-green-800">
                        Saved “{saved.name}” with all three options.{' '}
                        <Link className="underline" to={`/drawings?project=${saved.projectId}`}>View drawings</Link>{' · '}
                        <Link className="underline" to={`/viewer3d?project=${saved.projectId}`}>View in 3D</Link>
                      </p>
                    )}
                  </div>
                )}
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function ParameterField({
  param,
  value,
  onChange,
}: {
  param: DesignParameter;
  value: string | boolean;
  onChange: (v: string | boolean) => void;
}) {
  const id = `param-${param.id}`;
  if (param.type === 'boolean') {
    return (
      <label className="flex items-center gap-2 text-sm text-gray-700">
        <input type="checkbox" checked={value === true} onChange={(e) => onChange(e.target.checked)} />
        {param.name}
      </label>
    );
  }
  if (param.type === 'select') {
    return (
      <div>
        <label htmlFor={id} className="block text-sm font-medium text-gray-700 mb-1">{param.name}</label>
        <select
          id={id}
          value={String(value)}
          onChange={(e) => onChange(e.target.value)}
          className="w-full border border-gray-300 rounded-md px-3 py-2 text-sm bg-white"
        >
          {param.options?.map((o) => (
            <option key={o} value={o}>{o.replace(/_/g, ' ')}</option>
          ))}
        </select>
      </div>
    );
  }
  return (
    <Input
      id={id}
      label={param.unit ? `${param.name} (${param.unit})` : param.name}
      type="number"
      min={param.min}
      max={param.max}
      step={param.step}
      value={String(value)}
      onChange={(e) => onChange(e.target.value)}
    />
  );
}

function AlternativeCard({
  alt,
  selected,
  onSelect,
}: {
  alt: GeneratedAlternative;
  selected: boolean;
  onSelect: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onSelect}
      aria-pressed={selected}
      className={cn(
        'text-left bg-white rounded-lg p-4 border-2 space-y-2 focus:outline-none focus:ring-2 focus:ring-blue-500',
        selected ? 'border-blue-600' : 'border-gray-200 hover:border-gray-300',
      )}
    >
      <div className="flex items-start justify-between gap-2">
        <h3 className="font-semibold text-gray-900">{alt.name}</h3>
        {alt.recommended && (
          <span className="px-2 py-0.5 text-xs font-medium rounded-full bg-blue-100 text-blue-800">Recommended</span>
        )}
      </div>
      <p className="text-2xl font-bold text-gray-900">{formatCurrency(alt.cost_estimate, { decimals: 0 })}</p>
      <ComplianceBadge result={alt.compliance} />
      <dl className="text-sm text-gray-600 grid grid-cols-2 gap-y-1">
        <dt>Score</dt>
        <dd className="text-right text-gray-900">{formatNumber(alt.score, 1)} / 100</dd>
        <dt>Carbon</dt>
        <dd className="text-right text-gray-900">{formatNumber(alt.carbon_kg / 1000, 1)} t CO₂e</dd>
        <dt>Structural margin</dt>
        <dd className="text-right text-gray-900">
          {alt.structural_rating != null ? `${alt.structural_rating} / 10` : 'Not analysed'}
        </dd>
      </dl>
    </button>
  );
}

const SHOWN_PARAMETERS = [
  'base_width', 'embedment_depth', 'stem_thickness', 'base_thickness', 'width', 'footing_thickness', 'member_thickness',
];

function ComparisonTable({ alternatives, selectedId }: { alternatives: GeneratedAlternative[]; selectedId: string | null }) {
  const dimensionKeys = SHOWN_PARAMETERS.filter((k) => alternatives.some((a) => a.parameters[k] != null));
  const rows: { label: string; cell: (a: GeneratedAlternative) => string }[] = [
    ...dimensionKeys.map((k) => ({
      label: k.replace(/_/g, ' '),
      cell: (a: GeneratedAlternative) => `${formatNumber(Number(a.parameters[k]), 3)} m`,
    })),
    { label: 'concrete', cell: (a) => `${formatNumber(a.quantities.concrete_m3 ?? 0, 1)} m³` },
    { label: 'cost', cell: (a) => formatCurrency(a.cost_estimate, { decimals: 0 }) },
    { label: 'carbon', cell: (a) => `${formatNumber(a.carbon_kg / 1000, 1)} t CO₂e` },
    {
      label: 'checks passed',
      cell: (a) => `${a.compliance.passed} of ${a.compliance.total_checks}`,
    },
    { label: 'overall', cell: (a) => a.compliance.overall },
  ];
  return (
    <div className="bg-white border border-gray-200 rounded-lg overflow-x-auto">
      <table className="w-full text-sm">
        <caption className="sr-only">Comparison of the generated options</caption>
        <thead className="bg-gray-50 text-gray-600">
          <tr>
            <th scope="col" className="px-4 py-2 text-left font-medium">Compare</th>
            {alternatives.map((a) => (
              <th key={a.id} scope="col" className={cn('px-4 py-2 text-right font-medium', a.id === selectedId && 'text-blue-700')}>
                {a.name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="divide-y divide-gray-100">
          {rows.map((r) => (
            <tr key={r.label}>
              <th scope="row" className="px-4 py-2 text-left font-normal text-gray-600 capitalize">{r.label}</th>
              {alternatives.map((a) => (
                <td key={a.id} className="px-4 py-2 text-right">{r.cell(a)}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
