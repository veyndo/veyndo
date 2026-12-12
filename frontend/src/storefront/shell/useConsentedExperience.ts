/** Assign experiments only after current personalization consent; discard stale responses on withdrawal. */
import { useEffect } from "react";
import { shopApi, type Cart } from "../../shared/api/shop-api";
export type Experience = {
  experimentId?: string;
  canaryPercent?: number | null;
  variant: string;
  headline?: string;
  pages?: { control: string; treatment: string } | null;
};
export function useConsentedExperience(
  cart: Cart | undefined,
  adaptation: boolean,
  session: string,
  setExperience: (value: Experience) => void,
) {
  useEffect(() => {
    setExperience({ variant: "discovery" });
    if (!cart || !adaptation) return;
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    // A stopped or expired rollout must not remain active for an entire SPA visit.
    const refresh = async () => {
      try {
        const value = await shopApi<Experience>(
          "/api/experience",
          { session },
          cart.token,
        );
        if (!active) return;
        setExperience(value);
        if (value.canaryPercent) timer = setTimeout(refresh, 60000);
      } catch {
        if (active) setExperience({ variant: "discovery" });
      }
    };
    void refresh();
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [adaptation, cart?.id, cart?.token, session]);
}
