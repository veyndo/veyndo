/** Channel-scoped legal policy, explicit optional purposes and durable consumer requests. */
export const purposes = [
  "analytics",
  "personalization",
  "externalMedia",
  "maps",
  "marketing",
] as const;
export const documents = [
  "privacy",
  "terms",
  "withdrawal",
  "shipping",
  "accessibility",
  "disputes",
] as const;
export const sectors = [
  "general",
  "textiles",
  "food",
  "cosmetics",
  "electronics",
  "ageRestricted",
  "digital",
  "subscriptions",
  "regulated",
] as const;
export type Purpose = (typeof purposes)[number];
export type LegalConfig = {
  strictCheckout: boolean;
  consentDays: number;
  behaviorAnalytics?: {
    enabled: boolean;
    retentionDays: number;
    eventsPerHour: number;
  };
  purposes: Partial<Record<Purpose, boolean>>;
  services: {
    id: string;
    provider: string;
    purpose: Purpose;
    description: Record<string, string>;
    retention: string;
    privacyUrl: string;
  }[];
  documents: Partial<
    Record<(typeof documents)[number], Record<string, string>>
  >;
  sectors: string[];
  operatorNotes: Record<string, string>;
};
export type LegalPolicy = {
  data: LegalConfig;
  policyVersion: string;
  mainLocale: string;
  locales: string[];
  salesChannelId: string;
};
export type Consent = {
  choices: Partial<Record<Purpose, boolean>>;
  policyVersion: string;
  decided: boolean;
  expiresAt?: string;
  behaviorAnalyticsEnabled?: boolean;
};
export const defaultLegal = (): LegalConfig => ({
  strictCheckout: false,
  consentDays: 180,
  behaviorAnalytics: { enabled: true, retentionDays: 30, eventsPerHour: 500 },
  purposes: Object.fromEntries(purposes.map((p) => [p, true])),
  services: [],
  documents: {},
  sectors: ["general"],
  operatorNotes: {},
});
export type ConsumerRequest = {
  id: string;
  kind: string;
  state: string;
  revision: number;
  salesChannelId: string;
  data: {
    /** `null` once the person was erased. */
    name: string | null;
    email: string | null;
    reference: string;
    message: string | null;
    receivedAt: string;
    /** The person opened the link sent to their address. */
    identityVerified?: boolean;
    reviewNote?: string;
    /** The order a reviewed withdrawal was matched with. */
    orderId?: string;
    orderNumber?: string;
  };
};
