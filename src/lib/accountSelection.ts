import type { AccountWithUsage } from "../types";

export interface AccountSelectionPolicy {
  resetWithinMinutes?: number;
  requireKnownUsage?: boolean;
  excludeApiErrors?: boolean;
  minimumRemainingPercent?: number;
}

/** Rank accounts by remaining capacity, preferring healthy and non-expired subscriptions. */
export function rankEligibleAccounts(
  accounts: AccountWithUsage[],
  policy: AccountSelectionPolicy = {},
  now = Date.now()
): AccountWithUsage[] {
  const minimum = policy.minimumRemainingPercent ?? 0;
  return accounts.filter(account => {
    const usage = account.usage;
    if (policy.excludeApiErrors !== false && (!usage || usage.error || account.usageLoading)) return false;
    if (!usage && policy.requireKnownUsage) return false;
    if (account.subscription_expires_at && Date.parse(account.subscription_expires_at) <= now) return false;
    if (usage?.error) return false;
    const used = usage?.primary_used_percent ?? usage?.secondary_used_percent;
    if (used == null) return !policy.requireKnownUsage;
    return Number.isFinite(used) && 100 - used >= minimum && used < 99.5;
  }).sort((a, b) => {
    const remaining = (x: AccountWithUsage) => {
      const u = x.usage;
      const p = u?.primary_used_percent;
      const s = u?.secondary_used_percent;
      return 100 - Math.max(p ?? 0, s ?? 0);
    };
    const reset = (x: AccountWithUsage) => {
      const times = [x.usage?.primary_resets_at, x.usage?.secondary_resets_at]
        .filter((v): v is number => typeof v === "number");
      return times.length ? Math.min(...times) : Number.MAX_SAFE_INTEGER;
    };
    return remaining(b) - remaining(a) || reset(a) - reset(b);
  });
}

export function accountsNearReset(
  accounts: AccountWithUsage[],
  withinMinutes = 60,
  now = Date.now()
): AccountWithUsage[] {
  const horizon = now + withinMinutes * 60_000;
  return accounts.filter(account => {
    const resets = [account.usage?.primary_resets_at, account.usage?.secondary_resets_at]
      .filter((value): value is number => typeof value === "number");
    return resets.some(value => value > now && value <= horizon);
  });
}
