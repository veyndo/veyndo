/** One view of an unreleased build with made-up rows, opened by the browser runner of the interface review. The signed pass of the run replaces a login, and nothing is read from or written to the shop. */
import {
  useEffect,
  useState,
  type ComponentProps,
  type ComponentType,
  type ReactNode,
} from "react";
import NativeAppView from "../../../../../frontend/src/shared/apps/native/NativeAppView";
import type {
  AppRecord,
  NativePayload,
  Text,
} from "../../../../../frontend/src/shared/apps/native/types";
import { shopApi } from "../../../../../frontend/src/shared/api/shop-api";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import "../../../../../frontend/src/shared/styles/app-surfaces.css";
type ReviewSurface = {
  id: string;
  location: string;
  label: Text;
  actions: string[];
  public: boolean;
  native: NativePayload;
};
export type ReviewBuild = {
  app: string;
  digest: string;
  mainLocale: string;
  locales: string[];
  surfaces: ReviewSurface[];
  records: Record<string, AppRecord[]>;
  actions: { name: string; handler: string; entity?: string | null }[];
};
/** Every object a view can be bound to; the rows behind them are made up. */
const context = {
  productId: "sample-product",
  customerId: "sample-customer",
  orderId: "sample-order",
  companyId: "sample-company",
  unitId: "sample-unit",
};
/** What a view asks for its data; an app names its own paths. */
type Answers = ComponentProps<typeof NativeAppView>["request"];
/** Answers the actions of a view from the sample rows, so every state is the same in every language and size. */
export function sampleAnswers(build: ReviewBuild): Answers {
  return async (path, body) => {
    const name = path.split("/").at(-1);
    const action = build.actions.find((a) => a.name === name);
    const rows = build.records[action?.entity ?? ""] ?? [];
    if (action?.handler === "save")
      return { ...rows[0], ...(body as { fields?: object }).fields };
    return {
      elements: action?.handler === "list" ? rows : [],
      nextCursor: null,
    };
  };
}
/** The look of the shell that shows a view: Studio for the team, the shop for customers. */
type Frames = Record<"admin" | "shop", ComponentType<{ children: ReactNode }>>;
export default function ReviewPage({ frames }: { frames: Frames }) {
  const { locale } = useLocale();
  const query = new URLSearchParams(location.search);
  const id = query.get("reviewBuild") ?? "",
    pass = query.get("reviewPass") ?? "",
    wanted = query.get("reviewSurface");
  const [build, setBuild] = useState<ReviewBuild | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    shopApi<ReviewBuild>(
      `/api/developer/review-page/${encodeURIComponent(id)}?pass=${encodeURIComponent(pass)}`,
    ).then(setBuild, () => setFailed(true));
  }, [id, pass]);
  const surface = build?.surfaces.find((s) => s.id === wanted);
  if (!build || !surface)
    return (
      <div
        role="status"
        data-app-review={failed || build ? "failed" : "loading"}
      >
        …
      </div>
    );
  const Frame = frames[surface.public ? "shop" : "admin"];
  return (
    <Frame>
      <section
        className="app-surface"
        data-app-review="ready"
        data-digest={build.digest}
      >
        <div className="app-surface-heading">
          <h2>{contentText(surface.label, locale, build.mainLocale)}</h2>
        </div>
        <NativeAppView
          app={build.app}
          native={surface.native}
          request={sampleAnswers(build)}
          allowedActions={surface.actions}
          mainLocale={build.mainLocale}
          locales={build.locales}
          public={surface.public}
          context={context}
        />
      </section>
    </Frame>
  );
}
