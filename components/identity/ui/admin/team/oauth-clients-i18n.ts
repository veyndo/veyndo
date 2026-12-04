/** Four-language vocabulary of OAuth 2.0 machine clients: creation, scopes, rotation, revocation and the token endpoint. */
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
const words = {
  title: ["OAuth clients", "OAuth-Clients", "Clients OAuth", "Clientes OAuth"],
  intro: [
    "Machine clients exchange their secret at POST /api/oauth/token (client credentials) for a short-lived bearer token. Scopes never exceed your own rights and are rechecked on every request.",
    "Maschinen-Clients tauschen ihr Geheimnis unter POST /api/oauth/token (Client Credentials) gegen ein kurzlebiges Bearer-Token. Scopes übersteigen nie Ihre eigenen Rechte und werden bei jeder Anfrage erneut geprüft.",
    "Les clients machine échangent leur secret via POST /api/oauth/token (client credentials) contre un jeton bearer de courte durée. Les scopes ne dépassent jamais vos propres droits et sont revérifiés à chaque requête.",
    "Los clientes máquina intercambian su secreto en POST /api/oauth/token (client credentials) por un token bearer de corta duración. Los scopes nunca superan sus propios derechos y se comprueban en cada solicitud.",
  ],
  personalHint: [
    "Managing OAuth clients requires team.manage in a personal session.",
    "OAuth-Clients verwalten erfordert team.manage in einer persönlichen Sitzung.",
    "Gérer les clients OAuth exige team.manage dans une session personnelle.",
    "Gestionar clientes OAuth requiere team.manage en una sesión personal.",
  ],
  name: ["Client name", "Client-Name", "Nom du client", "Nombre del cliente"],
  days: [
    "Client validity in days (1–365)",
    "Gültigkeit des Clients in Tagen (1–365)",
    "Validité du client en jours (1–365)",
    "Validez del cliente en días (1–365)",
  ],
  lifetime: [
    "Token lifetime in seconds (60–86400)",
    "Token-Laufzeit in Sekunden (60–86400)",
    "Durée du jeton en secondes (60–86400)",
    "Duración del token en segundos (60–86400)",
  ],
  scopes: ["Scopes", "Scopes", "Scopes", "Scopes"],
  create: [
    "Create client",
    "Client erstellen",
    "Créer le client",
    "Crear cliente",
  ],
  once: [
    "Copy the client secret now. It is shown only once.",
    "Kopieren Sie das Client-Geheimnis jetzt. Es wird nur einmal angezeigt.",
    "Copiez le secret du client maintenant. Il n’est affiché qu’une fois.",
    "Copie ahora el secreto del cliente. Solo se muestra una vez.",
  ],
  clientId: ["Client ID", "Client-ID", "ID du client", "ID del cliente"],
  secret: [
    "Client secret",
    "Client-Geheimnis",
    "Secret du client",
    "Secreto del cliente",
  ],
  clear: [
    "Hide secret",
    "Geheimnis ausblenden",
    "Masquer le secret",
    "Ocultar secreto",
  ],
  rotate: [
    "Rotate secret",
    "Geheimnis erneuern",
    "Renouveler le secret",
    "Renovar secreto",
  ],
  grace: [
    "Previous secret stays valid for one hour",
    "Bisheriges Geheimnis bleibt eine Stunde gültig",
    "L’ancien secret reste valide une heure",
    "El secreto anterior sigue válido una hora",
  ],
  revoke: ["Revoke", "Widerrufen", "Révoquer", "Revocar"],
  revokeTitle: [
    "Revoke this OAuth client?",
    "Diesen OAuth-Client widerrufen?",
    "Révoquer ce client OAuth ?",
    "¿Revocar este cliente OAuth?",
  ],
  revokeBody: [
    "Its tokens stop working immediately.",
    "Seine Tokens funktionieren sofort nicht mehr.",
    "Ses jetons cessent immédiatement de fonctionner.",
    "Sus tokens dejan de funcionar de inmediato.",
  ],
  expires: ["Expires", "Gültig bis", "Expire", "Caduca"],
  lastUsed: ["Last token", "Letztes Token", "Dernier jeton", "Último token"],
  never: ["never", "nie", "jamais", "nunca"],
  revoked: ["Revoked", "Widerrufen", "Révoqué", "Revocado"],
} as const;
export type OAuthClientWord = keyof typeof words;
export function useOAuthClientText() {
  const { locale } = useLocale();
  const index = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: OAuthClientWord) => words[key][index];
}
