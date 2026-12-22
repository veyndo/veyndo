/** Service apps in the Studio: what the operator prepared for a version and a real call of its sandbox service. */
import { useLocale } from "./i18n";
export const appServiceWords = {
  service: [
    "App service",
    "Dienst der App",
    "Service de l’app",
    "Servicio de la app",
  ],
  sandbox: [
    "Sandbox service",
    "Sandbox-Dienst",
    "Service sandbox",
    "Servicio de sandbox",
  ],
  live: ["Live service", "Live-Dienst", "Service en ligne", "Servicio activo"],
  ready: [
    "Approved for this version",
    "Für diese Version freigegeben",
    "Approuvé pour cette version",
    "Aprobado para esta versión",
  ],
  unapproved: [
    "This version is not approved",
    "Diese Version ist nicht freigegeben",
    "Cette version n’est pas approuvée",
    "Esta versión no está aprobada",
  ],
  missing: [
    "Not set up",
    "Nicht eingerichtet",
    "Non configuré",
    "Sin configurar",
  ],
  noSandbox: [
    "Without a sandbox service, the actions of this app stay switched off in every sandbox.",
    "Ohne Sandbox-Dienst bleiben die Aktionen dieser App in jeder Sandbox abgeschaltet.",
    "Sans service sandbox, les actions de cette app restent désactivées dans chaque sandbox.",
    "Sin servicio de sandbox, las acciones de esta app quedan desactivadas en todas las sandbox.",
  ],
  fingerprint: [
    "Fingerprint the operator approves",
    "Fingerabdruck für die Freigabe durch den Betreiber",
    "Empreinte à approuver par l’exploitant",
    "Huella que aprueba el operador",
  ],
  boundary: [
    "The call reaches only the sandbox service, with its own access and test values. Live accounts and live settings are never used.",
    "Der Aufruf erreicht nur den Sandbox-Dienst mit eigenem Zugang und Testwerten. Live-Konten und Live-Einstellungen werden nie verwendet.",
    "L’appel n’atteint que le service sandbox, avec son propre accès et des valeurs de test. Les comptes et réglages réels ne sont jamais utilisés.",
    "La llamada solo llega al servicio de sandbox, con su propio acceso y valores de prueba. Nunca se usan cuentas ni ajustes reales.",
  ],
  install: [
    "Install in the sandbox and try it",
    "In der Sandbox installieren und ausprobieren",
    "Installer dans la sandbox et essayer",
    "Instalar en la sandbox y probar",
  ],
  action: ["Action", "Aktion", "Action", "Acción"],
  input: ["Input (JSON)", "Eingabe (JSON)", "Entrée (JSON)", "Entrada (JSON)"],
  notJson: [
    "This is not valid JSON.",
    "Das ist kein gültiges JSON.",
    "Ce JSON n’est pas valide.",
    "Este JSON no es válido.",
  ],
  call: [
    "Call the sandbox service",
    "Sandbox-Dienst aufrufen",
    "Appeler le service sandbox",
    "Llamar al servicio de sandbox",
  ],
  calling: ["Calling…", "Aufruf läuft …", "Appel en cours…", "Llamando…"],
  answer: [
    "Answer of the sandbox service",
    "Antwort des Sandbox-Dienstes",
    "Réponse du service sandbox",
    "Respuesta del servicio de sandbox",
  ],
} as const;
export type AppServiceKey = keyof typeof appServiceWords;
export function useAppServiceText() {
  const { locale } = useLocale();
  const index = locale.startsWith("de")
    ? 1
    : locale.startsWith("fr")
      ? 2
      : locale.startsWith("es")
        ? 3
        : 0;
  return (key: AppServiceKey) => appServiceWords[key][index];
}
