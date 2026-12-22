/** The business overview as the server answers it: recent records per kind, and which lists this member may not read. */
export type OverviewData = {
  models: Array<{ modelId: string; version: string; compiledDigest: string }>;
  agreements: Array<{
    agreementId: string;
    modelId: string;
    modelVersion: string;
    status: string;
    openObligations: number;
  }>;
  pools: Array<{ resourceKey: string; totalCapacity: number; unit: string }>;
  reservations: Array<{
    id: string;
    resourceKey: string;
    orderId?: string | null;
    /** Seconds since the epoch. */
    startsAt: number;
    endsAt: number;
    quantity: number;
  }>;
  entitlements: Array<{
    id: string;
    orderId: string;
    subjectId: string;
    holderId: string;
    state: string;
    usedCount: number;
    maxUses?: number | null;
  }>;
  rentals: Array<{
    id: string;
    orderId: string;
    resourceKey: string;
    state: string;
    depositMinor: number;
  }>;
  /** Metered periods without amounts; `periodRatings` adds them for members who may read payments. */
  usagePeriods: Array<{
    subscriptionId: string;
    periodKey: string;
    totalUnits: number;
  }>;
  splits: Array<{
    orderId: string;
    currency: string;
    currencyScale: number;
    grossMinor: number;
    shares: Array<{ partyId: string; role: string; shareMinor: number }>;
    releasedParties: string[];
  }>;
  periodRatings: Array<{
    subscriptionId: string;
    periodKey: string;
    totalUnits: number;
    totalMinor: number;
    currency: string;
  }>;
  /** Lists the member's rights leave out. They are empty here, which says nothing about the business. */
  withheld?: string[];
};

export type OverviewList = Exclude<keyof OverviewData, "withheld" | "models">;

/** A record count, or why there is none: the rights leave it out, or the overview did not load. */
export type RecordCount = number | "withheld" | "unavailable";

export function recordCount(
  overview: OverviewData | null,
  list: OverviewList,
): RecordCount {
  if (overview?.withheld?.includes(list)) return "withheld";
  return overview?.[list]?.length ?? "unavailable";
}

export type DynamicOverviewCounts = {
  agreements: RecordCount;
  pools: RecordCount;
  rentals: RecordCount;
  entitlements: RecordCount;
  usagePeriods: RecordCount;
  splits: RecordCount;
};

export const overviewCounts = (
  overview: OverviewData | null,
): DynamicOverviewCounts => ({
  agreements: recordCount(overview, "agreements"),
  pools: recordCount(overview, "pools"),
  rentals: recordCount(overview, "rentals"),
  entitlements: recordCount(overview, "entitlements"),
  usagePeriods: recordCount(overview, "usagePeriods"),
  splits: recordCount(overview, "splits"),
});
