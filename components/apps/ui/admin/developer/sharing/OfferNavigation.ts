/** Opens the offer of another shop from any place of the developer area that names one. */
import { createContext } from "react";
export const OfferNavigation = createContext<(id: string) => void>(() => {});
