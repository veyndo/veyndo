/** Linked entity navigation keeps native editors, browser deep links and back paths in the same tenant scope. */
import { useCallback, useEffect, useRef, useState } from "react";
import type { Tab } from "./navigation";
import { studioRegistry } from "./registry/first-party";
export type EntityTarget = {
  tab: "customers" | "orders" | "productData";
  id: string;
};
export type OpenEntity = (
  tab: EntityTarget["tab"],
  id: string,
  destinationScope?: string,
) => void;
/** The named business view of an area; an unknown name opens the area itself. */
const viewOf = (tab: Tab, view: string | null | undefined) =>
  studioRegistry.route(tab)?.views?.find((entry) => entry.id === view)?.id;
export function useEntityNavigation(scope: string, allowed: Tab[]) {
  const initial = () => {
    const q = new URLSearchParams(location.search),
      tab = q.get("studio") as Tab;
    const valid = allowed.includes(tab)
      ? tab
      : allowed.includes("workspace")
        ? "workspace"
        : "assistant";
    return {
      tab: valid,
      view: valid === tab ? viewOf(valid, q.get("view")) : undefined,
      id: ["customers", "orders", "productData"].includes(valid)
        ? (q.get("entity") ?? "")
        : "",
    };
  };
  const [tab, setTab] = useState<Tab>(() => initial().tab);
  const [view, setView] = useState<string | undefined>(() => initial().view);
  const [entityTarget, setEntityTarget] = useState<EntityTarget | undefined>(
    () => {
      const v = initial();
      return v.id ? { tab: v.tab as EntityTarget["tab"], id: v.id } : undefined;
    },
  );
  const pending = useRef<{ scope: string; target: EntityTarget } | undefined>(
    undefined,
  );
  const stack = useRef<{ tab: Tab; view?: string; target?: EntityTarget }[]>(
      [],
    ),
    previousScope = useRef(scope);
  const update = useCallback(
    (next: Tab, target?: EntityTarget, replace = false, nextView?: string) => {
      const shown = viewOf(next, nextView);
      setTab(next);
      setView(shown);
      setEntityTarget(target);
      const url = new URL(location.href);
      url.searchParams.set("studio", next);
      if (target) url.searchParams.set("entity", target.id);
      else url.searchParams.delete("entity");
      if (shown) url.searchParams.set("view", shown);
      else url.searchParams.delete("view");
      history[replace ? "replaceState" : "pushState"](null, "", url);
    },
    [],
  );
  const selectTab = (next: Tab, nextView?: string) => {
    stack.current = [];
    update(next, undefined, false, nextView);
  };
  const openEntity: OpenEntity = (next, id, destinationScope = scope) => {
    if (destinationScope !== scope) {
      pending.current = { scope: destinationScope, target: { tab: next, id } };
      stack.current = [];
      update(next);
      return;
    }
    pending.current = undefined;
    stack.current.push({ tab, view, target: entityTarget });
    update(next, { tab: next, id });
  };
  const entityBack = () => {
    const prior = stack.current.pop();
    update(prior?.tab ?? tab, prior?.target, false, prior?.view);
  };
  useEffect(() => {
    if (previousScope.current !== scope) {
      previousScope.current = scope;
      stack.current = [];
      const target =
        pending.current?.scope === scope ? pending.current.target : undefined;
      pending.current = undefined;
      update(
        target && allowed.includes(target.tab) ? target.tab : tab,
        target && allowed.includes(target.tab) ? target : undefined,
        true,
        view,
      );
    }
  }, [scope, tab, view, update]);
  useEffect(() => {
    const pop = () => {
      const v = initial();
      setTab(v.tab);
      setView(v.view);
      setEntityTarget(
        v.id ? { tab: v.tab as EntityTarget["tab"], id: v.id } : undefined,
      );
      stack.current = [];
    };
    window.addEventListener("popstate", pop);
    return () => window.removeEventListener("popstate", pop);
  }, []);
  return { tab, view, setTab, selectTab, entityTarget, openEntity, entityBack };
}
