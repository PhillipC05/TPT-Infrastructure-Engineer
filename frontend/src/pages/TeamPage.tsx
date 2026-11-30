import { useState } from 'react';
import { Input } from '../components/ui';
import { DataTable, type Column } from '../components/masterdata/DataTable';
import { useTeam, useUpdateTeamMember } from '../hooks/useTeam';
import { useAuthStore } from '../store/authStore';
import type { TeamMember } from '../lib/api';
import { formatDate } from '../lib/utils';

const ROLES = ['owner', 'engineer', 'surveyor', 'project_manager', 'draftsman', 'contractor', 'supplier', 'viewer'];

const label = (role: string) =>
  role.replace('_', ' ').replace(/^./, (c) => c.toUpperCase());

export default function TeamPage() {
  const [search, setSearch] = useState('');
  const query = useTeam(search);
  const update = useUpdateTeamMember();
  const me = useAuthStore((s) => s.user);
  const isOwner = me?.role?.toLowerCase() === 'owner';
  const [error, setError] = useState<string | null>(null);

  function change(id: string, input: { role?: string; is_active?: boolean }) {
    setError(null);
    update.mutate(
      { id, ...input },
      {
        onError: (e) => {
          const detail = (e as { response?: { data?: { detail?: unknown } } })?.response?.data?.detail;
          setError(typeof detail === 'string' ? detail : 'Could not update that team member.');
        },
      },
    );
  }

  const columns: Column<TeamMember>[] = [
    {
      key: 'name',
      header: 'Name',
      render: (m) => (
        <span className="font-medium text-gray-900">
          {m.first_name} {m.last_name}
          {m.id === me?.id && <span className="ml-2 text-xs text-gray-500">(you)</span>}
        </span>
      ),
    },
    { key: 'email', header: 'Email', render: (m) => m.email },
    {
      key: 'role',
      header: 'Role',
      render: (m) =>
        isOwner ? (
          <select
            aria-label={`Role for ${m.first_name} ${m.last_name}`}
            value={m.role.toLowerCase()}
            onChange={(e) => change(m.id, { role: e.target.value })}
            className="border border-gray-300 rounded-md px-2 py-1 text-sm"
          >
            {ROLES.map((r) => (
              <option key={r} value={r}>{label(r)}</option>
            ))}
          </select>
        ) : (
          label(m.role)
        ),
    },
    {
      key: 'status',
      header: 'Status',
      render: (m) => (
        <span className={`px-2 py-1 text-xs font-medium rounded-full ${m.is_active ? 'bg-green-100 text-green-700' : 'bg-gray-100 text-gray-600'}`}>
          {m.is_active ? 'Active' : 'Inactive'}
        </span>
      ),
    },
    { key: 'joined', header: 'Joined', render: (m) => formatDate(m.created_at) },
  ];

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold text-gray-900">Team</h1>
        <p className="text-gray-500 mt-1">
          People in your organisation. They appear in the assignee list on schedule tasks.
          {!isOwner && ' Only an owner can change roles.'}
        </p>
      </div>

      <Input
        placeholder="Search team…"
        aria-label="Search team"
        value={search}
        onChange={(e) => setSearch(e.target.value)}
      />

      {error && <div className="bg-red-50 border border-red-200 text-red-700 px-4 py-3 rounded-md text-sm">{error}</div>}

      <DataTable
        columns={columns}
        rows={query.data ?? []}
        rowKey={(m) => m.id}
        loading={query.isLoading}
        emptyText={search ? 'No team members match.' : 'No team members yet.'}
        actions={
          isOwner
            ? (m) => (
                <button
                  type="button"
                  className="text-sm text-blue-600 hover:underline"
                  onClick={() => change(m.id, { is_active: !m.is_active })}
                >
                  {m.is_active ? 'Deactivate' : 'Reactivate'}
                </button>
              )
            : undefined
        }
      />
    </div>
  );
}
