/** Names the public addresses of an installation the way the server does: in the page, before the code reads them. */
import { afterEach } from "vitest";
import {
  INSTALLATION_META,
  type Installation,
} from "../../src/shared/api/installation";

export const HOSTED: Installation = {
  shopDomain: "shops.example.test",
  studioOrigin: "https://studio.example.test",
};
export function nameInstallation(value: Installation) {
  document.querySelector(`meta[name="${INSTALLATION_META}"]`)?.remove();
  const meta = document.createElement("meta");
  meta.name = INSTALLATION_META;
  meta.content = JSON.stringify(value);
  document.head.append(meta);
}
afterEach(() =>
  document.querySelector(`meta[name="${INSTALLATION_META}"]`)?.remove(),
);
