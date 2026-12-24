/** Why a generated page was not built, measured or put online. The server states the reason and what it concerns as `/glass/<reason>/<name>`; nothing changed in any of these cases. */
const reasons: Record<string, readonly string[]> = {
  locked: [
    "Locked on the page that is online: {name}. This version would change or remove it, so everything stays as it is. Whoever may change the settings of the shop can let it be replaced.",
    "Auf der Seite, die online ist, gesperrt: {name}. Diese Version würde das ändern oder entfernen, deshalb bleibt alles, wie es ist. Wer die Einstellungen des Shops ändern darf, kann es ersetzen lassen.",
    "Verrouillé sur la page en ligne : {name}. Cette version le modifierait ou le supprimerait, donc rien ne change. Une personne autorisée à modifier les paramètres de la boutique peut le laisser remplacer.",
    "Bloqueado en la página en línea: {name}. Esta versión lo cambiaría o lo quitaría, así que todo sigue igual. Quien pueda cambiar los ajustes de la tienda puede permitir que se sustituya.",
  ],
  lockRight: [
    "Only somebody who may change the settings of the shop can replace what is locked on the page that is online: {name}. Everything stays as it is.",
    "Nur wer die Einstellungen des Shops ändern darf, kann ersetzen, was auf der Seite gesperrt ist, die online ist: {name}. Alles bleibt, wie es ist.",
    "Seule une personne autorisée à modifier les paramètres de la boutique peut remplacer ce qui est verrouillé sur la page en ligne : {name}. Rien ne change.",
    "Solo quien pueda cambiar los ajustes de la tienda puede sustituir lo que está bloqueado en la página en línea: {name}. Todo sigue igual.",
  ],
  live: [
    "Pages are built and measured in the live shop, because the page verifier does not reach a private sandbox. Release the sandbox first, then build the page there.",
    "Seiten werden im Live-Shop gebaut und gemessen, weil der Seitenprüfer keine private Sandbox erreicht. Veröffentliche zuerst die Sandbox und baue die Seite dann dort.",
    "Les pages sont construites et mesurées dans la boutique en ligne, car le vérificateur de pages n’atteint pas un espace de test privé. Publiez d’abord l’espace de test, puis construisez-y la page.",
    "Las páginas se construyen y se miden en la tienda en vivo, porque el verificador de páginas no llega a un entorno de pruebas privado. Publica primero el entorno y construye allí la página.",
  ],
};

/** The localized reason; undefined for any other problem. */
export function glassError(
  pointer: string | undefined,
  language: number,
): string | undefined {
  const [, reason = "", name = ""] =
    /^\/glass\/([A-Za-z]+)\/(.*)$/.exec(pointer ?? "") ?? [];
  return reasons[reason]?.[language]?.replace(
    "{name}",
    name.replaceAll("~1", "/").replaceAll("~0", "~"),
  );
}

/** Whether a page was refused because the live one holds locked areas a person can let give way. */
export const refusedOverLock = (error: unknown): boolean =>
  !!(error as { pointer?: string } | null)?.pointer?.startsWith(
    "/glass/locked/",
  );
