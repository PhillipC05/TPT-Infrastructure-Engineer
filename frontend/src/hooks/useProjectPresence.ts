import { useEffect, useRef, useState } from 'react';
import { projectSocketUrl, storedToken } from '../lib/api';

export interface PresentUser {
  user_id: string;
  name: string;
}

/**
 * Who is looking at a project right now, from the project WebSocket. The token is sent as a
 * subprotocol, as the server expects. The list is empty until the server answers.
 */
export function useProjectPresence(
  projectId: string | undefined,
  onEvent?: (msg: { type?: string; [key: string]: unknown }) => void,
): PresentUser[] {
  const [users, setUsers] = useState<PresentUser[]>([]);
  // The latest callback is read on each message, so a new callback does not reconnect the socket.
  const onEventRef = useRef(onEvent);
  useEffect(() => {
    onEventRef.current = onEvent;
  });

  useEffect(() => {
    const token = storedToken();
    if (!projectId || !token) return;
    const socket = new WebSocket(projectSocketUrl(projectId), ['tpt.v1', token]);

    socket.onmessage = (event) => {
      let msg: { type?: string; users?: PresentUser[]; user_id?: string; name?: string };
      try {
        msg = JSON.parse(String(event.data));
      } catch {
        return;
      }
      onEventRef.current?.(msg as { type?: string; [key: string]: unknown });
      if (msg.type === 'presence_list' && Array.isArray(msg.users)) {
        setUsers(msg.users.map((u) => ({ user_id: u.user_id, name: u.name })));
      } else if (msg.type === 'user_joined' && msg.user_id) {
        const joined = { user_id: msg.user_id, name: msg.name ?? 'Someone' };
        setUsers((prev) => (prev.some((u) => u.user_id === joined.user_id) ? prev : [...prev, joined]));
      } else if (msg.type === 'user_left' && msg.user_id) {
        const leftId = msg.user_id;
        setUsers((prev) => prev.filter((u) => u.user_id !== leftId));
      }
    };

    return () => {
      socket.close();
      setUsers([]);
    };
  }, [projectId]);

  return users;
}
