import { useAuthStore } from '../store/authStore';

// Roles the backend refuses every write to (`READ_ONLY_ROLES` in backend-rs/src/auth.rs).
const READ_ONLY_ROLES = ['viewer', 'contractor', 'supplier'];

/** Whether a role may change data. Matches the backend, which compares role names in lower case. */
export function canWrite(role: string | null | undefined): boolean {
  if (!role) return false;
  return !READ_ONLY_ROLES.includes(role.toLowerCase());
}

/** Whether the signed-in user may change data. Hide write actions when this is false. */
export function useCanWrite(): boolean {
  return useAuthStore((state) => canWrite(state.user?.role));
}
