/** Standalone embed entry (`/assets/elements.js`): injects the kit styles once and defines every part element, `<veyndo-document>` and `<veyndo-commerce-flow>`. */
import {
  injectCatalogStyles,
  registerDocumentElement,
} from "../../kit/catalog";
import { parts, registerPartElements } from "../../kit/storefront";
import { registerFlowElement } from "./flow-element";

// Hosts outside the Veyndo storefront load only this script; styles travel with it.
injectCatalogStyles();
registerPartElements(parts);
registerDocumentElement();
// The script comes from the shop, so its own address is the shop's.
registerFlowElement(new URL(import.meta.url).origin);
