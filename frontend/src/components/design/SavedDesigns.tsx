import { useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Button, useConfirm } from '../ui';
import { ProjectPicker } from '../pickers';
import { DesignViewer, type ViewerTab } from './DesignViewer';
import { api, type DesignView } from '../../lib/api';
import { cn, formatCurrency, formatDate } from '../../lib/utils';

interface SavedDesign {
  id: string;
  name: string;
  type: string;
  status: string;
  cost_estimate: number | null;
  structural_rating: number | null;
  drawing_data: (Partial<DesignView> & { generated?: boolean }) | null;
  created_at: string;
}

interface Props {
  title: string;
  description: string;
  /** Tab to open first: the drawings screen opens on the section, the 3D screen on the model. */
  defaultTab: ViewerTab;
}

function hasGeometry(d: SavedDesign): d is SavedDesign & { drawing_data: DesignView } {
  return !!d.drawing_data?.geometry?.section2d;
}

/** Designs saved to a project, drawn from the geometry stored with each one. */
export function SavedDesigns({ title, description, defaultTab }: Props) {
  const { confirm, confirmDialog } = useConfirm();
  const [search, setSearch] = useSearchParams();
  const projectId = search.get('project');
  const queryClient = useQueryClient();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const designsQuery = useQuery({
    queryKey: ['designs', projectId],
    queryFn: () => api.getProjectDesigns(projectId!) as Promise<SavedDesign[]>,
    enabled: !!projectId,
  });
  const designs = designsQuery.data ?? [];
  const selected = designs.find((d) => d.id === selectedId) ?? designs.find(hasGeometry) ?? null;

  function chooseProject(id: string | null) {
    setSearch(id ? { project: id } : {}, { replace: true });
    setSelectedId(null);
  }

  async function remove(design: SavedDesign) {
    if (!projectId || !(await confirm({ title: 'Delete design', message: `Delete the design “${design.name}”? This cannot be undone.`, confirmLabel: 'Delete', destructive: true }))) return;
    try {
      await api.deleteProjectDesign(projectId, design.id);
      await queryClient.invalidateQueries({ queryKey: ['designs', projectId] });
      setSelectedId(null);
    } catch {
      setError('Could not delete the design.');
    }
  }

  return (
    <div className="space-y-6">
    {confirmDialog}
      <div className="flex flex-col sm:flex-row justify-between items-start sm:items-center gap-4">
        <div>
          <h1 className="text-2xl font-bold text-gray-900">{title}</h1>
          <p className="text-gray-500 mt-1">{description}</p>
        </div>
        <Link
          to={projectId ? `/designs?project=${projectId}` : '/designs'}
          className="inline-flex items-center h-10 px-4 text-sm font-medium rounded-md bg-blue-600 text-white hover:bg-blue-700"
        >
          Generate a design
        </Link>
      </div>

      <div className="max-w-md">
        <ProjectPicker value={projectId} onChange={chooseProject} clearable={false} />
      </div>

      {error && <div role="alert" className="bg-red-50 border border-red-200 text-red-700 px-4 py-3 rounded-md text-sm">{error}</div>}

      {!projectId && <p className="text-gray-500">Choose a project to see its designs.</p>}
      {projectId && designsQuery.isLoading && <p className="text-gray-500">Loading designs…</p>}
      {projectId && !designsQuery.isLoading && designs.length === 0 && (
        <div className="bg-white border border-dashed border-gray-300 rounded-lg p-10 text-center text-gray-500">
          This project has no designs yet.{' '}
          <Link className="text-blue-700 underline" to={`/designs?project=${projectId}`}>Generate one</Link>.
        </div>
      )}

      {designs.length > 0 && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
          <ul className="lg:col-span-3 space-y-2" aria-label="Designs">
            {designs.map((d) => (
              <li key={d.id}>
                <button
                  type="button"
                  onClick={() => setSelectedId(d.id)}
                  aria-pressed={d.id === selected?.id}
                  className={cn(
                    'w-full text-left bg-white rounded-lg border-2 p-3 focus:outline-none focus:ring-2 focus:ring-blue-500',
                    d.id === selected?.id ? 'border-blue-600' : 'border-gray-200 hover:border-gray-300',
                  )}
                >
                  <p className="font-medium text-gray-900">{d.name}</p>
                  <p className="text-xs text-gray-500">
                    {d.type.replace(/_/g, ' ')} · {formatDate(d.created_at)}
                  </p>
                  <p className="text-sm text-gray-700 mt-1">{formatCurrency(d.cost_estimate, { decimals: 0 })}</p>
                  {!hasGeometry(d) && <p className="text-xs text-gray-500 mt-1">No drawing saved</p>}
                </button>
              </li>
            ))}
          </ul>

          <div className="lg:col-span-9">
            {selected && hasGeometry(selected) ? (
              <div className="bg-white border border-gray-200 rounded-lg p-4 space-y-4">
                <div className="flex items-start justify-between gap-4">
                  <h2 className="text-lg font-semibold text-gray-900">{selected.name}</h2>
                  <Button size="sm" variant="ghost" onClick={() => remove(selected)}>Delete design</Button>
                </div>
                <DesignViewer
                  key={selected.id}
                  design={selected.drawing_data}
                  name={selected.name}
                  defaultTab={defaultTab}
                />
              </div>
            ) : (
              <div className="bg-white border border-dashed border-gray-300 rounded-lg p-10 text-center text-gray-500">
                {selected
                  ? 'This design was saved without a drawing. Generate it again to get a drawing and 3D model.'
                  : 'Choose a design to view.'}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
