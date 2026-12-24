/** Localized request guidance across all transports; original diagnostics remain available to developer tools. */
import {
  catalogIntakeErrors,
  catalogCsvRowError,
} from "./catalog-intake-errors";
import { getLocale } from "./i18n";
import { configurationErrors } from "./configuration-errors-i18n";
import { appSwapErrors, appUpgradeErrors } from "./app-upgrade-errors-i18n";
import { appStudioErrors } from "./app-studio-errors-i18n";
import { appCapabilityWords } from "./app-capability-i18n";
import { appCapabilityErrors } from "./app-capability-errors-i18n";
import { lifecycleValidationErrors } from "./native-lifecycle-i18n";
import {
  agentAdmissionErrors,
  agentAllowanceExhausted,
} from "./agent-errors-i18n";
import { paymentErrors } from "./payment-errors-i18n";
import { recordErrors } from "./record-errors-i18n";
import { moveErrors } from "./move-errors-i18n";
import { offerError, offerErrors } from "./offer-errors-i18n";
import { packageError } from "./package-errors-i18n";
import { ofWriter, releaseError, releaseErrors } from "./release-errors-i18n";
import { modelErrors } from "../media/model-errors-i18n";
const messages: Record<string, readonly string[]> = {
  "Both sides changed the same place; a person decides which value stays": [
    "This was changed after the proposal was made. Choose which value stays where both changed the same place.",
    "Das wurde nach dem Vorschlag geändert. Wähle, welcher Wert bleibt, wo beide dieselbe Stelle geändert haben.",
    "Ceci a été modifié après la proposition. Choisissez la valeur à conserver là où les deux ont modifié le même endroit.",
    "Esto se cambió después de la propuesta. Elige qué valor se conserva donde ambos cambiaron el mismo lugar.",
  ],
  "App record changed since the proposal, and the version it started from is unknown; prepare it again":
    [
      "This was changed after the proposal was made, and the version it started from is no longer available. Ask for a new proposal; nothing was saved.",
      "Das wurde nach dem Vorschlag geändert, und die Fassung, von der er ausging, ist nicht mehr vorhanden. Bitte um einen neuen Vorschlag. Es wurde nichts gespeichert.",
      "Ceci a été modifié après la proposition, et sa version de départ n’est plus disponible. Demandez une nouvelle proposition ; rien n’a été enregistré.",
      "Esto se cambió después de la propuesta y ya no está disponible la versión de la que partía. Pide una nueva propuesta; no se guardó nada.",
    ],
  "Configuration changed since the proposal, and the version it started from is unknown; prepare it again":
    [
      "This was changed after the proposal was made, and the version it started from is no longer available. Ask for a new proposal; nothing was saved.",
      "Das wurde nach dem Vorschlag geändert, und die Fassung, von der er ausging, ist nicht mehr vorhanden. Bitte um einen neuen Vorschlag. Es wurde nichts gespeichert.",
      "Ceci a été modifié après la proposition, et sa version de départ n’est plus disponible. Demandez une nouvelle proposition ; rien n’a été enregistré.",
      "Esto se cambió después de la propuesta y ya no está disponible la versión de la que partía. Pide una nueva propuesta; no se guardó nada.",
    ],
  "Consent contact data missing; enter the agreed email or phone, or withdraw marketing consent":
    [
      "Enter the email or phone required for your marketing choice, or withdraw optional marketing under Privacy choices before retrying. No order has been placed.",
      "Trage die für deine Werbeauswahl benötigte E-Mail oder Telefonnummer ein oder widerrufe die optionale Werbung unter Datenschutzauswahl. Danach kannst du erneut abschließen. Es wurde keine Bestellung angelegt.",
      "Renseignez l’e-mail ou le téléphone requis pour votre choix marketing, ou retirez ce consentement dans les choix de confidentialité, puis réessayez. Aucune commande n’a été créée.",
      "Introduce el correo o teléfono requerido para tu elección de marketing, o retira ese consentimiento en Privacidad y reintenta. No se ha creado ningún pedido.",
    ],
  // Company details: name the field instead of the generic validation hint.
  "Structured address requires city and country": [
    "Choose the country from the list. A street address also needs the city and country before it can be saved.",
    "Wähle das Land aus der Liste. Eine Straßenadresse braucht außerdem Ort und Land, bevor sie gespeichert werden kann.",
    "Choisissez le pays dans la liste. Une adresse avec rue nécessite aussi la ville et le pays avant l’enregistrement.",
    "Elige el país de la lista. Una dirección con calle también necesita la ciudad y el país antes de guardarse.",
  ],
  "Company name and address required": [
    "Enter the company name and an address before saving.",
    "Trage vor dem Speichern den Firmennamen und eine Adresse ein.",
    "Saisissez le nom de l’entreprise et une adresse avant d’enregistrer.",
    "Introduce el nombre de la empresa y una dirección antes de guardar.",
  ],
  "Unknown company country": [
    "Choose the company country from the list.",
    "Wähle das Land des Unternehmens aus der Liste.",
    "Choisissez le pays de l’entreprise dans la liste.",
    "Elige el país de la empresa de la lista.",
  ],
  "Unknown company subdivision": [
    "Choose a region that belongs to the selected country.",
    "Wähle eine Region, die zum ausgewählten Land gehört.",
    "Choisissez une région du pays sélectionné.",
    "Elige una región del país seleccionado.",
  ],
  "Invalid company URL": [
    "Enter the website as a full address starting with https://.",
    "Gib die Website als vollständige Adresse mit https:// ein.",
    "Saisissez le site web comme adresse complète commençant par https://.",
    "Introduce el sitio web como dirección completa que empiece por https://.",
  ],
  ...modelErrors,
  ...paymentErrors,
  ...releaseErrors,
  ...recordErrors,
  ...offerErrors,
  ...moveErrors,
  ...agentAdmissionErrors,
  ...configurationErrors,
  ...appUpgradeErrors,
  ...appCapabilityErrors,
  ...catalogIntakeErrors,
  ...lifecycleValidationErrors,
  "Configure seller details before creating receipts": [
    "Complete and save the seller details under Settings → Company details, then create the receipt again. The sale is already recorded; do not submit it again.",
    "Vervollständige und speichere die Verkäuferdaten unter Einstellungen → Stammdaten und erstelle dann den Beleg erneut. Der Verkauf ist bereits erfasst; schließe ihn nicht noch einmal ab.",
    "Complétez et enregistrez les coordonnées du vendeur dans Paramètres → Informations de l’entreprise, puis créez à nouveau le justificatif. La vente est déjà enregistrée ; ne la validez pas une seconde fois.",
    "Completa y guarda los datos del vendedor en Configuración → Datos de la empresa y vuelve a crear el comprobante. La venta ya está registrada; no la envíes otra vez.",
  ],
  "AI cannot change an existing native workflow; use its versioned workflow editor":
    [
      "This proposal changes an existing order or quote workflow. Edit it under Connections → Order & quote workflows, then review and save a new version. Your app is unchanged.",
      "Dieser Vorschlag verändert einen bestehenden Bestell- oder Angebotsablauf. Bearbeite ihn unter Verbindungen → Bestell- & Angebotsabläufe, prüfe ihn und speichere eine neue Version. Deine App bleibt unverändert.",
      "Cette proposition modifie un workflow existant. Modifiez-le dans Connexions → Workflows commandes et devis, vérifiez et enregistrez une nouvelle version. L’app reste inchangée.",
      "Esta propuesta modifica un flujo existente. Edítalo en Conexiones → Flujos de pedidos y presupuestos, revísalo y guarda una nueva versión. La app no ha cambiado.",
    ],
  "Design provider unavailable; your page is unchanged": [
    "The design provider is unavailable. Check the central AI connection and retry; your saved page is unchanged.",
    "Der Design-Anbieter ist nicht erreichbar. Prüfe die zentrale KI-Verbindung und versuche es erneut; deine Seite bleibt unverändert.",
    "Le fournisseur de design est indisponible. Vérifiez la connexion IA et réessayez ; la page reste inchangée.",
    "El proveedor de diseño no está disponible. Revisa la conexión IA y reintenta; la página no ha cambiado.",
  ],
  "A page already uses this address in this channel": [
    "This page address is already used in this channel. Choose another address or edit the existing page.",
    "Diese Seitenadresse wird in diesem Kanal bereits verwendet. Wähle eine andere Adresse oder bearbeite die bestehende Seite.",
    "Cette adresse existe déjà sur ce canal. Choisissez-en une autre ou modifiez la page existante.",
    "Esta dirección ya existe en el canal. Elige otra o edita la página existente.",
  ],
  "Page changed during design generation": [
    "The page changed during generation. Reload and prepare new alternatives.",
    "Die Seite wurde während der Generierung geändert. Lade sie neu und bereite neue Alternativen vor.",
    "La page a changé pendant la génération. Actualisez et préparez de nouvelles variantes.",
    "La página cambió durante la generación. Actualiza y prepara nuevas alternativas.",
  ],
  "Workspace changed in another window; reload before saving": [
    "Your workspace changed in another window. Reload before saving; your local arrangement is still visible.",
    "Dein Arbeitsplatz wurde in einem anderen Fenster geändert. Lade vor dem Speichern neu; deine lokale Anordnung bleibt sichtbar.",
    "Votre espace a changé dans une autre fenêtre. Actualisez avant d’enregistrer.",
    "Tu espacio cambió en otra ventana. Actualiza antes de guardar.",
  ],

  "Customer already exists; select the existing customer": [
    "This email already belongs to a customer. Select the existing customer instead.",
    "Für diese E-Mail besteht bereits ein Kunde. Wähle den bestehenden Kunden aus.",
    "Cette adresse correspond déjà à un client. Sélectionnez ce client.",
    "Este correo ya pertenece a un cliente. Selecciona el cliente existente.",
  ],
  "Complete customer profile and billing address required": [
    "Complete the customer details and billing address.",
    "Vervollständige die Kundendaten und die Rechnungsadresse.",
    "Complétez les coordonnées du client et l’adresse de facturation.",
    "Completa los datos del cliente y la dirección de facturación.",
  ],
  "Address country unavailable": [
    "Select a country enabled for this shop.",
    "Wähle ein für diesen Shop freigegebenes Land.",
    "Choisissez un pays activé pour cette boutique.",
    "Elige un país habilitado para esta tienda.",
  ],
  "Buyer payment required for this provider": [
    "This provider requires the buyer to pay. Select a configured manual payment method for an admin order.",
    "Bei diesem Anbieter muss der Käufer selbst bezahlen. Wähle für die Admin-Bestellung eine eingerichtete manuelle Zahlungsart.",
    "Ce prestataire exige un paiement par l’acheteur. Choisissez un mode de paiement manuel pour cette commande.",
    "Este proveedor requiere que pague el comprador. Elige un método de pago manual para este pedido.",
  ],
  "Buyer payment required for this provider; review the configured manual payment again":
    [
      "The payment configuration changed. Review the order and select a manual payment method.",
      "Die Zahlungskonfiguration wurde geändert. Prüfe die Bestellung erneut und wähle eine manuelle Zahlungsart.",
      "La configuration du paiement a changé. Vérifiez la commande et choisissez un paiement manuel.",
      "La configuración de pago cambió. Revisa el pedido y elige un pago manual.",
    ],
  "Product unavailable in sales channel; review the order again": [
    "A product is no longer available in this channel. Edit and review the order again.",
    "Ein Produkt ist in diesem Kanal nicht mehr verfügbar. Bearbeite und prüfe die Bestellung erneut.",
    "Un produit n’est plus disponible sur ce canal. Modifiez et vérifiez la commande.",
    "Un producto ya no está disponible en este canal. Edita y revisa el pedido.",
  ],
  "Order language unavailable": [
    "Select a language enabled for this sales channel.",
    "Wähle eine für diesen Verkaufskanal freigegebene Sprache.",
    "Choisissez une langue activée pour ce canal de vente.",
    "Elige un idioma habilitado para este canal de ventas.",
  ],
  "Customer unavailable": [
    "The selected customer is unavailable. Select an active customer from this shop.",
    "Der ausgewählte Kunde ist nicht verfügbar. Wähle einen aktiven Kunden aus diesem Shop.",
    "Le client sélectionné est indisponible. Choisissez un client actif de cette boutique.",
    "El cliente seleccionado no está disponible. Elige un cliente activo de esta tienda.",
  ],

  "Advice sources changed during inference; ask again": [
    "Products or supporting information changed while the answer was being prepared. Please ask again.",
    "Produkte oder Belege wurden während der Antwort geändert. Bitte frage erneut.",
    "Les produits ou les sources ont changé pendant la préparation de la réponse. Veuillez réessayer.",
    "Los productos o las fuentes cambiaron durante la respuesta. Vuelve a preguntar.",
  ],
  "Private advice context changed during inference; ask again": [
    "Your private preferences or permission changed while the answer was being prepared. Please ask again.",
    "Deine privaten Präferenzen oder deine Freigabe wurden während der Antwort geändert. Bitte frage erneut.",
    "Vos préférences privées ou votre autorisation ont changé pendant la réponse. Veuillez réessayer.",
    "Tus preferencias privadas o tu permiso cambiaron durante la respuesta. Vuelve a preguntar.",
  ],
  "Invalid app ontology mapping": [
    "Check the graph mapping: select an enabled AI model, a native list action, a valid type and existing fields.",
    "Prüfe die Graph-Zuordnung: Wähle ein für KI freigegebenes Modell, eine native Leseaktion, einen gültigen Typ und vorhandene Felder.",
    "Vérifiez le graphe : modèle autorisé pour l’IA, action de lecture native, type valide et champs existants.",
    "Revisa el grafo: modelo habilitado para IA, acción de lectura nativa, tipo válido y campos existentes.",
  ],
  "Workspace ID already exists": [
    "This shop ID is already in use. Choose another ID and create the shop again.",
    "Diese Shopkennung ist bereits vergeben. Wähle eine andere Kennung und erstelle den Shop erneut.",
    "Cet identifiant de boutique est déjà utilisé. Choisissez-en un autre et réessayez.",
    "Este identificador de tienda ya está en uso. Elige otro y vuelve a crear la tienda.",
  ],
  "Account already exists": [
    "An account with this email already exists. Sign in instead.",
    "Für diese E-Mail besteht bereits ein Konto. Bitte melde dich an.",
    "Un compte existe déjà avec cette adresse e-mail. Connectez-vous.",
    "Ya existe una cuenta con este correo. Inicia sesión.",
  ],
  "Checkout changed; review your order again": [
    "The price or checkout changed. Review your order again before placing it.",
    "Preis oder Checkout haben sich geändert. Prüfe die Bestellung vor dem Abschluss erneut.",
    "Le prix ou la commande a changé. Vérifiez avant de commander.",
    "El precio o el pedido cambió. Revisa antes de realizar el pedido.",
  ],
  "Checkout confirmation could not be verified": [
    "We could not check your confirmation. Check your orders before trying again.",
    "Wir konnten die Bestätigung nicht prüfen. Schau vor einem weiteren Versuch in deine Bestellungen.",
    "Nous n’avons pas pu vérifier votre confirmation. Consultez vos commandes avant de réessayer.",
    "No pudimos comprobar la confirmación. Revisa tus pedidos antes de volver a intentarlo.",
  ],
  "Database capacity busy; retry later": [
    "The shop is busy. Please try again shortly.",
    "Der Shop ist gerade ausgelastet. Bitte versuche es gleich erneut.",
    "La boutique est occupée. Veuillez réessayer dans un instant.",
    "La tienda está ocupada. Inténtalo de nuevo en un momento.",
  ],
  "Another change of this shop is still being written; retry in a moment": [
    "Another change is still being saved. Try again in a moment.",
    "Eine andere Änderung wird noch gespeichert. Versuche es gleich noch einmal.",
    "Une autre modification est encore en cours d’enregistrement. Réessayez dans un instant.",
    "Otro cambio se está guardando todavía. Inténtalo de nuevo en un momento.",
  ],
  "Customer group is assigned to customers": [
    "Assign the customers to another group before removing this group.",
    "Ordne die Kunden einer anderen Gruppe zu, bevor du diese Gruppe entfernst.",
    "Réaffectez les clients avant de supprimer ce groupe.",
    "Asigna los clientes a otro grupo antes de eliminar este grupo.",
  ],
  "Customer group is assigned to advanced prices": [
    "Update the product quantity prices before removing this group.",
    "Passe die Produkt-Staffelpreise an, bevor du diese Gruppe entfernst.",
    "Modifiez les prix dégressifs avant de supprimer ce groupe.",
    "Actualiza los precios por cantidad antes de eliminar este grupo.",
  ],
  "Customer group is used by a rule or flow": [
    "Update the rules or flows referencing this group before removing it.",
    "Passe die Regeln oder Flows an, die diese Gruppe verwenden, bevor du sie entfernst.",
    "Modifiez les règles ou flux utilisant ce groupe avant sa suppression.",
    "Actualiza las reglas o flujos que usan este grupo antes de eliminarlo.",
  ],
  "Unknown customer group": [
    "Choose a configured customer group.",
    "Wähle eine eingerichtete Kundengruppe.",
    "Choisissez un groupe client configuré.",
    "Elige un grupo de clientes configurado.",
  ],
  "Product number already exists": [
    "This product number is already used in this shop. Choose another number.",
    "Diese Produktnummer wird im Shop bereits verwendet. Wähle eine andere Nummer.",
    "Ce numéro de produit est déjà utilisé. Choisissez un autre numéro.",
    "Este número de producto ya está en uso. Elige otro número.",
  ],
  "No order matches the reference of this withdrawal": [
    "No order of this shop has this number. Check it, or save the review without an order.",
    "In diesem Shop gibt es keine Bestellung mit dieser Nummer. Prüfe sie oder speichere die Prüfung ohne Bestellung.",
    "Aucune commande de cette boutique ne porte ce numéro. Vérifiez-le ou enregistrez l’examen sans commande.",
    "Ningún pedido de esta tienda tiene este número. Compruébalo o guarda la revisión sin pedido.",
  ],
  "Product sources changed; ask again": [
    "The product or its sources changed while answering. Please ask again for current information.",
    "Das Produkt oder seine Quellen wurden während der Antwort geändert. Frage erneut nach den aktuellen Angaben.",
    "Le produit ou ses sources ont changé pendant la réponse. Posez à nouveau votre question.",
    "El producto o sus fuentes cambiaron durante la respuesta. Vuelve a preguntar para obtener datos actuales.",
  ],
  "Product changed": [
    "Another change was saved. Keep your draft and reload the product before merging it.",
    "Eine andere Änderung wurde gespeichert. Bewahre deinen Entwurf und lade das Produkt vor dem Zusammenführen neu.",
    "Une autre modification a été enregistrée. Conservez votre brouillon et rechargez le produit.",
    "Se guardó otro cambio. Conserva tu borrador y vuelve a cargar el producto.",
  ],
  "Category parent is unavailable or creates a cycle": [
    "Choose an existing parent outside this category's own branch.",
    "Wähle eine bestehende übergeordnete Kategorie außerhalb dieses eigenen Zweigs.",
    "Choisissez un parent existant hors de la branche de cette catégorie.",
    "Elige una categoría superior existente fuera de esta misma rama.",
  ],
  "Category changed": [
    "The category changed. Reload it before saving your changes.",
    "Die Kategorie wurde geändert. Lade sie vor dem Speichern neu.",
    "La catégorie a changé. Rechargez-la avant d'enregistrer.",
    "La categoría cambió. Vuelve a cargarla antes de guardar.",
  ],
  "Invalid credentials": [
    "Email or password is incorrect.",
    "E-Mail oder Passwort ist falsch.",
    "Adresse e-mail ou mot de passe incorrect.",
    "El correo o la contraseña son incorrectos.",
  ],
  "Insufficient stock": [
    "This quantity is no longer available. Choose another quantity or variant.",
    "Diese Menge ist nicht mehr verfügbar. Wähle eine andere Menge oder Variante.",
    "Cette quantité n’est plus disponible. Choisissez une autre quantité ou variante.",
    "Esta cantidad ya no está disponible. Elige otra cantidad o variante.",
  ],
  "This confirmation link was used already or has expired": [
    "This link was used already or is older than seven days. File the request again to get a new one.",
    "Dieser Link wurde schon benutzt oder ist älter als sieben Tage. Stelle die Anfrage erneut, um einen neuen zu bekommen.",
    "Ce lien a déjà été utilisé ou date de plus de sept jours. Renouvelez la demande pour en recevoir un nouveau.",
    "Este enlace ya se ha usado o tiene más de siete días. Presenta la solicitud de nuevo para recibir otro.",
  ],
  "Cart revision changed; reload before editing": [
    "The cart has changed. Refresh it before continuing.",
    "Der Warenkorb hat sich geändert. Lade ihn vor dem Fortfahren neu.",
    "Le panier a changé. Actualisez-le avant de continuer.",
    "El carrito ha cambiado. Actualízalo antes de continuar.",
  ],
  "Live content changed; resolve before release": [
    "The live shop has changed. Resolve the conflict before publishing.",
    "Der Live-Shop hat sich geändert. Löse den Konflikt vor der Veröffentlichung.",
    "La boutique en ligne a changé. Résolvez le conflit avant publication.",
    "La tienda publicada ha cambiado. Resuelve el conflicto antes de publicar.",
  ],
};
const fallback: Record<string, readonly string[]> = {
  401: [
    "Please sign in again.",
    "Bitte melde dich erneut an.",
    "Veuillez vous reconnecter.",
    "Vuelve a iniciar sesión.",
  ],
  403: [
    "Your account cannot perform this action in this shop.",
    "Dein Konto darf diese Aktion in diesem Shop nicht ausführen.",
    "Votre compte ne peut pas effectuer cette action dans cette boutique.",
    "Tu cuenta no puede realizar esta acción en esta tienda.",
  ],
  404: [
    "This item is unavailable in the selected shop or sales channel.",
    "Dieser Eintrag ist im ausgewählten Shop oder Verkaufskanal nicht verfügbar.",
    "Cet élément n’est pas disponible dans cette boutique ou ce canal.",
    "Este elemento no está disponible en la tienda o canal seleccionado.",
  ],
  409: [
    "The data has changed. Refresh and review before trying again.",
    "Die Daten haben sich geändert. Lade sie neu und prüfe sie vor einem neuen Versuch.",
    "Les données ont changé. Actualisez et vérifiez avant de réessayer.",
    "Los datos han cambiado. Actualiza y revisa antes de volver a intentarlo.",
  ],
  429: [
    "The service is busy. Try again shortly.",
    "Der Dienst ist ausgelastet. Versuche es gleich noch einmal.",
    "Le service est occupé. Réessayez dans un instant.",
    "El servicio está ocupado. Inténtalo de nuevo en un momento.",
  ],
  400: [
    "Check the required fields, translations and selected settings.",
    "Prüfe die Pflichtfelder, Übersetzungen und ausgewählten Einstellungen.",
    "Vérifiez les champs requis, les traductions et les paramètres sélectionnés.",
    "Revisa los campos obligatorios, traducciones y ajustes seleccionados.",
  ],
  500: [
    "The service could not complete the request. Try again or check its configuration.",
    "Der Dienst konnte die Anfrage nicht abschließen. Versuche es erneut oder prüfe seine Konfiguration.",
    "Le service n’a pas pu traiter la demande. Réessayez ou vérifiez sa configuration.",
    "El servicio no pudo completar la solicitud. Inténtalo de nuevo o revisa su configuración.",
  ],
};
export function responseError(
  detail: string,
  status: number,
  problem?: {
    pointer?: string;
    kind?: string;
    approval?: unknown;
    documents?: unknown[];
  },
): Error {
  const i = { "en-GB": 0, "de-DE": 1, "fr-FR": 2, "es-ES": 3 }[getLocale()];
  // Identify the declared field from structured metadata, never by parsing diagnostic prose.
  const example =
    problem?.kind === "validation_error" && typeof problem.pointer === "string"
      ? /^(?:\/capability\/examples|\/configuration\/inputs\/examples)\/(\d+)\/(?:expected|expectedFeeMinor)$/.exec(
          problem.pointer,
        )
      : null;
  const csvRow = problem?.pointer?.match(/^\/catalogIntake\/rows\/(\d+)$/);
  const binding =
    status === 400 && problem?.kind === "validation_error"
      ? problem.pointer?.match(
          /^\/views\/(\d+)\/blocks\/(\d+)\/(?:readAction|writeAction)$/,
        )
      : null;
  const bindingText = [
    "In view {view}, block {block} needs a valid data action. Select the block in Design and connect its read or save action under Connections, then prepare the proposal again.",
    "In Ansicht {view} benötigt Baustein {block} eine gültige Datenaktion. Wähle den Baustein unter Gestaltung aus und verbinde seine Lese- oder Speicheraktion unter Verbindungen. Bereite den Vorschlag danach erneut vor.",
    "Dans la vue {view}, le bloc {block} nécessite une action de données valide. Sélectionnez le bloc dans Design et reliez son action de lecture ou d’enregistrement dans Connexions, puis préparez à nouveau la proposition.",
    "En la vista {view}, el bloque {block} necesita una acción de datos válida. Selecciona el bloque en Diseño y conecta su acción de lectura o guardado en Conexiones. Después prepara la propuesta de nuevo.",
  ];
  const message = binding
    ? bindingText[i]
        .replace("{view}", String(Number(binding[1]) + 1))
        .replace("{block}", String(Number(binding[2]) + 1))
    : csvRow
      ? catalogCsvRowError[i].replace("{row}", csvRow[1])
      : example && Number(example[1]) < 12
        ? appCapabilityWords.exampleFailure[i].replace(
            "{example}",
            String(Number(example[1]) + 1),
          )
        : problem?.kind === "quota_exceeded" &&
            problem.pointer === "/agentBudget"
          ? agentAllowanceExhausted[i]
          : ((ofWriter(problem?.pointer) ? messages[detail]?.[i] : undefined) ??
            releaseError(problem?.pointer, i) ??
            packageError(problem?.pointer, i) ??
            offerError(problem?.pointer, i, getLocale()) ??
            ((messages[detail] ??
              appStudioErrors[`${problem?.kind} ${problem?.pointer}`] ??
              (problem?.kind === "conflict" &&
                appSwapErrors[problem.pointer ?? ""])) ||
              (fallback[String(status)] ?? fallback[500]))[i]);
  const error = new Error(message);
  Object.assign(error, {
    diagnostic: detail,
    status,
    ...(problem?.pointer ? { pointer: problem.pointer } : {}),
    ...(problem?.approval ? { approval: problem.approval } : {}),
    // Documents that wait for a person because a proposal and their own edit changed the same place.
    ...(problem?.documents ? { documents: problem.documents } : {}),
  });
  return error;
}
