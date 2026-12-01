import { describe, expect, it } from 'vitest';
import { canWrite } from './permissions';

describe('canWrite', () => {
  it('lets the roles that change data do so, in any case', () => {
    for (const role of ['OWNER', 'ENGINEER', 'project_manager', 'Surveyor', 'DRAFTSMAN']) {
      expect(canWrite(role), role).toBe(true);
    }
  });

  it('refuses the read-only roles the backend refuses', () => {
    for (const role of ['VIEWER', 'contractor', 'SUPPLIER']) {
      expect(canWrite(role), role).toBe(false);
    }
  });

  it('refuses a user with no role', () => {
    expect(canWrite(undefined)).toBe(false);
    expect(canWrite(null)).toBe(false);
  });
});
