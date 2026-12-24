/** The Studio registry: validates extensions once and answers route, navigation and slot questions in registration order. */
import { allows } from "./define";
import {
  contributionLocations,
  type BusinessPlacement,
  type Contribution,
  type NavigationEntry,
  type NavigationGroup,
  type SlotLocation,
  type StudioExtension,
  type StudioRoute,
} from "./types";

export const navigationGroups: NavigationGroup[] = [
  "intelligence",
  "commerce",
  "experiences",
  "workspace",
];

export function createStudioRegistry<Id extends string>(
  extensions: StudioExtension[],
) {
  const routes: StudioRoute<Id>[] = [];
  const contributions: (Contribution & { owner: string; index: number })[] = [];
  const seen = new Set<string>();
  for (const extension of extensions) {
    if (seen.has(extension.id))
      throw Error(`Duplicate Studio extension ${extension.id}`);
    seen.add(extension.id);
    for (const route of extension.routes ?? []) {
      if (routes.some((known) => known.id === route.id))
        throw Error(`Duplicate Studio route ${route.id}`);
      if (!route.rights.any.length)
        throw Error(`Studio route ${route.id} admits nobody`);
      const views = route.views ?? [];
      if (new Set(views.map((view) => view.id)).size !== views.length)
        throw Error(`Duplicate view of Studio route ${route.id}`);
      routes.push(route as StudioRoute<Id>);
    }
    for (const contribution of extension.contributions ?? []) {
      if (
        !contributionLocations[contribution.kind].includes(
          contribution.location,
        )
      )
        throw Error(
          `${contribution.kind} ${contribution.id} cannot use ${contribution.location}`,
        );
      if (contributions.some((known) => known.id === contribution.id))
        throw Error(`Duplicate Studio contribution ${contribution.id}`);
      contributions.push({
        ...contribution,
        owner: extension.id,
        index: contributions.length,
      });
    }
  }
  const byId = new Map(routes.map((route) => [route.id as string, route]));
  /** What the active business models put first: views and routes the rights open, in declared order. */
  const business = (
    granted: string[],
    commitments: readonly string[],
  ): NavigationEntry<Id>[] => {
    const active = (placement: BusinessPlacement | undefined) =>
      !!placement &&
      placement.commitments.some((kind) => commitments.includes(kind));
    return routes
      .filter((route) => allows(route.rights, granted))
      .flatMap(({ id, icon, business, views = [] }) => [
        ...views
          .filter(
            (view) => active(view.business) && allows(view.rights, granted),
          )
          .map((view) => ({
            entry: { id, view: view.id, icon: view.icon },
            position: view.business.position,
          })),
        ...(active(business)
          ? [{ entry: { id, icon }, position: business!.position }]
          : []),
      ])
      .sort((a, b) => a.position - b.position)
      .map(({ entry }) => entry);
  };
  return {
    routes,
    route: (id: Id) => byId.get(id),
    canOpen: (id: Id, granted: string[], view?: string) => {
      const route = byId.get(id);
      if (!route || !allows(route.rights, granted)) return false;
      if (!view) return true;
      if (route.openViews) return true;
      const known = route.views?.find((entry) => entry.id === view);
      return !!known && allows(known.rights, granted);
    },
    /** The view an address names, when the route has it. */
    view: (id: Id, view: string | null | undefined): string | undefined => {
      const route = byId.get(id);
      if (route?.openViews && view && /^[A-Za-z0-9][\w.:@-]{0,199}$/.test(view))
        return view;
      return route?.views?.find((entry) => entry.id === view)?.id;
    },
    /** The first entry of the active business, otherwise the first route the rights open in registration order. */
    firstEntry: (
      granted: string[],
      commitments: readonly string[] = [],
    ): NavigationEntry<Id> | undefined =>
      business(granted, commitments)[0] ??
      routes.find((route) => allows(route.rights, granted)),
    /**
     * Sidebar groups in fixed order, each with the entries the rights open. The commitments of the
     * shop's active business models put matching entries first in a group of their own; every other
     * area stays in its group. Without commitments there is no such group.
     */
    navigation: (granted: string[], commitments: readonly string[] = []) => {
      const first = business(granted, commitments);
      const lifted = new Set<string>(
        first.filter((entry) => !entry.view).map((entry) => entry.id),
      );
      const groups: {
        group: NavigationGroup | "business";
        routes: NavigationEntry<Id>[];
      }[] = [
        { group: "business", routes: first },
        ...navigationGroups.map((group) => ({
          group,
          routes: routes
            .filter(
              (route) =>
                route.group === group &&
                !lifted.has(route.id) &&
                allows(route.rights, granted),
            )
            .sort((a, b) => (a.position ?? 0) - (b.position ?? 0)),
        })),
      ];
      return groups.filter((entry) => entry.routes.length);
    },
    /** Contributions to `location` the rights admit, ordered. */
    contributions: <L extends SlotLocation>(location: L, granted: string[]) =>
      contributions
        .filter(
          (contribution) =>
            contribution.location === location &&
            allows(contribution.rights, granted),
        )
        .sort(
          (a, b) => (a.order ?? 0) - (b.order ?? 0) || a.index - b.index,
        ) as unknown as (Contribution<L> & { owner: string })[],
  };
}

export type StudioRegistry<Id extends string> = ReturnType<
  typeof createStudioRegistry<Id>
>;
