export interface Access {
  access: 'available' | 'trial' | 'expired' | 'owned';
  ends: number;
  price?: string;
  status: 'checking' | 'ready' | 'unavailable' | 'pending' | 'buying' | 'error';
}

export type Operation = 'status' | 'trial' | 'buy' | 'restore';

export function offerVisible(next: Access, previous: Access | undefined, open: boolean) {
  if (!previous && open) return true;
  if (next.access === 'owned') return open && previous?.access === 'owned';
  if (next.access === 'trial') return open && previous?.access === 'trial';
  return open || previous?.access !== next.access;
}
