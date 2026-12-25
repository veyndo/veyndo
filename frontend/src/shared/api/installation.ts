/** The public addresses of this installation, named by the server in the page. The code has no host names of its own: a page without them stays on its own origin. */
export type Installation = {
  /** Domain below which every shop has its own host. */
  shopDomain?: string;
  /** Where Studio, sign-in and the operator console live. */
  studioOrigin?: string;
  /** The separate page designer, when the operator runs one. */
  experienceOrigin?: string;
  /** Folder of the handbook this installation links to. */
  documentationUrl?: string;
};
export const INSTALLATION_META = "veyndo-installation";
let read: { content: string; value: Installation } | undefined;

export function installation(): Installation {
  const content =
    document.querySelector<HTMLMetaElement>(`meta[name="${INSTALLATION_META}"]`)
      ?.content ?? "";
  if (read?.content !== content) {
    let value: Installation = {};
    try {
      value = content ? (JSON.parse(content) as Installation) : {};
    } catch {
      // An unreadable description names nothing.
    }
    read = { content, value };
  }
  return read.value;
}

/** The public HTTPS Studio host; undefined for a local installation. */
export function studioHost(): string | undefined {
  try {
    const url = new URL(installation().studioOrigin ?? "");
    return url.protocol === "https:" ? url.host : undefined;
  } catch {
    return undefined;
  }
}

/** Whether a host belongs to the public addresses of this installation. */
export function publicHost(host: string): boolean {
  const { shopDomain } = installation();
  return (
    !!shopDomain &&
    (host === shopDomain ||
      host.endsWith(`.${shopDomain}`) ||
      host === studioHost())
  );
}

/** What a host shows without a path: the directory of sign-ins, the operator console, or the shop. */
export function hostEntry(host: string): "directory" | "console" | "shop" {
  const { shopDomain } = installation();
  if (["127.0.0.1", "localhost", "[::1]"].includes(host)) return "shop";
  // Without a domain for shops the public host still names no shop by itself.
  if (!shopDomain) return host === studioHost() ? "console" : "shop";
  if (host === `admin.${shopDomain}`) return "directory";
  return host === shopDomain || host === studioHost() || !publicHost(host)
    ? "console"
    : "shop";
}

const SOURCE = "https://github.com/veyndo/veyndo";
/** The source of this software. A person may open it; nothing loads it. */
export const sourceRepository = SOURCE;

/** A handbook page: in the configured handbook, else in the source repository. */
export function documentation(page?: string, section?: string): string {
  const { documentationUrl } = installation();
  const anchor = section ? `#${section}` : "";
  if (documentationUrl)
    return page
      ? `${documentationUrl}/${page}.html${anchor}`
      : `${documentationUrl}/`;
  return page
    ? `${SOURCE}/blob/main/docs/${page}.md${anchor}`
    : `${SOURCE}/tree/main/docs`;
}
