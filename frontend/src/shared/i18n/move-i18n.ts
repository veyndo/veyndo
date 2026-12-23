/** Moving a shop between two installations, for its owner and for the operator: EN/DE/FR/ES. */
import { useLocale } from "./i18n";
export const moveWords = {
  title: [
    "Move the shop",
    "Shop umziehen",
    "Déménager la boutique",
    "Trasladar la tienda",
  ],
  hint: [
    "To another installation, with everything it owes",
    "Zu einer anderen Installation, mit allem, was offen ist",
    "Vers une autre installation, avec tout ce qui reste dû",
    "A otra instalación, con todo lo que tiene pendiente",
  ],
  intro: [
    "The shop goes on at another installation with its orders, open payments, deposits and bookings. It takes no order while it moves.",
    "Der Shop macht an einer anderen Installation weiter, mit Bestellungen, offenen Zahlungen, Kautionen und Buchungen. Während des Umzugs nimmt er keine Bestellung an.",
    "La boutique continue sur une autre installation avec ses commandes, ses paiements en cours, ses cautions et ses réservations. Elle ne prend aucune commande pendant le déménagement.",
    "La tienda continúa en otra instalación con sus pedidos, pagos abiertos, fianzas y reservas. Durante el traslado no acepta pedidos.",
  ],
  ownerOnly: [
    "Only the owner can move the shop.",
    "Nur der Inhaber kann den Shop umziehen.",
    "Seul le propriétaire peut déménager la boutique.",
    "Solo el propietario puede trasladar la tienda.",
  ],
  targetKey: [
    "Key of the target installation",
    "Schlüssel der Ziel-Installation",
    "Clé de l’installation de destination",
    "Clave de la instalación de destino",
  ],
  targetKeyHint: [
    "The operator of the target finds it on the platform under “Moving shops”.",
    "Der Betreiber des Ziels findet ihn auf der Plattform unter „Umziehende Shops“.",
    "L’exploitant de la destination la trouve sur la plateforme sous « Boutiques en déménagement ».",
    "El operador del destino la encuentra en la plataforma, en «Tiendas en traslado».",
  ],
  retention: [
    "Days the locked copy stays here",
    "Tage, die die gesperrte Kopie hier bleibt",
    "Jours pendant lesquels la copie verrouillée reste ici",
    "Días que la copia bloqueada permanece aquí",
  ],
  code: [
    "Code of your second factor",
    "Code deines zweiten Faktors",
    "Code de votre second facteur",
    "Código de tu segundo factor",
  ],
  codeHint: [
    "Six digits from your app, or a recovery code. Without a second factor, set one up in your account first.",
    "Sechs Ziffern aus deiner App oder ein Wiederherstellungscode. Ohne zweiten Faktor richtest du ihn zuerst in deinem Konto ein.",
    "Six chiffres de votre application ou un code de secours. Sans second facteur, configurez-en d’abord un dans votre compte.",
    "Seis cifras de tu aplicación o un código de recuperación. Si no tienes segundo factor, configúralo antes en tu cuenta.",
  ],
  start: [
    "Freeze and pack",
    "Einfrieren und packen",
    "Geler et préparer",
    "Congelar y empaquetar",
  ],
  newMove: [
    "Start a move",
    "Umzug beginnen",
    "Commencer un déménagement",
    "Empezar un traslado",
  ],
  startQuestion: [
    "Freeze the shop now?",
    "Shop jetzt einfrieren?",
    "Geler la boutique maintenant ?",
    "¿Congelar la tienda ahora?",
  ],
  startConsequence: [
    "From now on nobody can order or change anything here. You can take the move back until you hand the shop over.",
    "Ab jetzt kann hier niemand mehr bestellen oder etwas ändern. Bis zur Übergabe kannst du den Umzug zurücknehmen.",
    "À partir de maintenant, personne ne peut commander ni modifier quoi que ce soit ici. Vous pouvez annuler le déménagement jusqu’à la remise.",
    "A partir de ahora nadie puede pedir ni cambiar nada aquí. Puedes anular el traslado hasta la entrega.",
  ],
  notNow: ["Not now", "Jetzt nicht", "Pas maintenant", "Ahora no"],
  leaves: [
    "Leaves, started {date}",
    "Zieht weg, begonnen am {date}",
    "Part, début le {date}",
    "Se va, inicio el {date}",
  ],
  arrives: [
    "Arrives, started {date}",
    "Kommt an, begonnen am {date}",
    "Arrive, début le {date}",
    "Llega, inicio el {date}",
  ],
  freezing: [
    "Running work is being finished",
    "Laufende Arbeit wird abgeschlossen",
    "Les travaux en cours se terminent",
    "Se termina el trabajo en curso",
  ],
  packing: [
    "The archive is being made",
    "Das Archiv wird erstellt",
    "L’archive est en cours de création",
    "Se está creando el archivo",
  ],
  ready: [
    "The archive is ready",
    "Das Archiv ist fertig",
    "L’archive est prête",
    "El archivo está listo",
  ],
  confirmed: [
    "The shop has left",
    "Der Shop ist umgezogen",
    "La boutique est partie",
    "La tienda se ha trasladado",
  ],
  deleting: [
    "The locked copy is being deleted",
    "Die gesperrte Kopie wird gelöscht",
    "La copie verrouillée est en cours de suppression",
    "Se está borrando la copia bloqueada",
  ],
  deleted: [
    "The copy is deleted",
    "Die Kopie ist gelöscht",
    "La copie est supprimée",
    "La copia está borrada",
  ],
  cancelled: ["Taken back", "Zurückgenommen", "Annulé", "Anulado"],
  failed: [
    "The move stopped",
    "Der Umzug wurde angehalten",
    "Le déménagement s’est arrêté",
    "El traslado se ha detenido",
  ],
  receiving: [
    "Waiting for the archive",
    "Wartet auf das Archiv",
    "En attente de l’archive",
    "Esperando el archivo",
  ],
  checking: [
    "Being checked",
    "Wird geprüft",
    "Vérification en cours",
    "En comprobación",
  ],
  arrived: [
    "Arrived, not open yet",
    "Angekommen, noch nicht geöffnet",
    "Arrivée, pas encore ouverte",
    "Ha llegado, aún no está abierta",
  ],
  open: ["Open", "Geöffnet", "Ouverte", "Abierta"],
  refused: ["Refused", "Abgelehnt", "Refusée", "Rechazada"],
  discarded: ["Removed", "Entfernt", "Retirée", "Eliminada"],
  reason: ["Reason", "Grund", "Raison", "Motivo"],
  archive: ["Archive", "Archiv", "Archive", "Archivo"],
  fingerprint: [
    "Fingerprint of the archive",
    "Fingerabdruck des Archivs",
    "Empreinte de l’archive",
    "Huella del archivo",
  ],
  fingerprintHint: [
    "Give it to the operator of the target on another way than the file.",
    "Gib ihn dem Betreiber des Ziels auf einem anderen Weg als die Datei.",
    "Transmettez-la à l’exploitant de la destination par une autre voie que le fichier.",
    "Dásela al operador del destino por una vía distinta de la del archivo.",
  ],
  fingerprintFromSource: [
    "As the owner reads it at the source. Without it the shop is not taken in.",
    "So, wie ihn der Inhaber an der Quelle liest. Ohne ihn wird der Shop nicht aufgenommen.",
    "Telle que le propriétaire la lit à l’origine. Sans elle, la boutique n’est pas accueillie.",
    "Tal como la lee el propietario en el origen. Sin ella no se recibe la tienda.",
  ],
  download: [
    "Load the archive",
    "Archiv laden",
    "Télécharger l’archive",
    "Descargar el archivo",
  ],
  balance: ["Balances", "Kontostände", "Soldes", "Saldos"],
  obligation: [
    "Open obligations",
    "Offene Pflichten",
    "Obligations en cours",
    "Obligaciones abiertas",
  ],
  hold: [
    "Reserved places and goods",
    "Reservierte Plätze und Waren",
    "Places et articles réservés",
    "Plazas y artículos reservados",
  ],
  booking: [
    "Bookings and rentals",
    "Buchungen und Verleih",
    "Réservations et locations",
    "Reservas y alquileres",
  ],
  payout: [
    "Partner payouts",
    "Auszahlungen an Partner",
    "Versements aux partenaires",
    "Pagos a socios",
  ],
  payment: [
    "Payments without an outcome",
    "Zahlungen ohne Ergebnis",
    "Paiements sans résultat",
    "Pagos sin resultado",
  ],
  usage: [
    "Unbilled usage",
    "Nicht abgerechnete Nutzung",
    "Consommation non facturée",
    "Consumo sin facturar",
  ],
  takeBack: [
    "Take the move back",
    "Umzug zurücknehmen",
    "Annuler le déménagement",
    "Anular el traslado",
  ],
  takeBackHint: [
    "The shop opens here again, as it was.",
    "Der Shop öffnet hier wieder, so wie er war.",
    "La boutique rouvre ici, telle qu’elle était.",
    "La tienda vuelve a abrir aquí, tal como estaba.",
  ],
  arrivalCode: [
    "Arrival code of the target",
    "Ankunftscode des Ziels",
    "Code d’arrivée de la destination",
    "Código de llegada del destino",
  ],
  arrivalCodeHint: [
    "The target shows it once the shop has arrived there and was checked.",
    "Das Ziel zeigt ihn, sobald der Shop dort angekommen und geprüft ist.",
    "La destination l’affiche dès que la boutique est arrivée et vérifiée.",
    "El destino lo muestra cuando la tienda ha llegado y se ha comprobado.",
  ],
  handOver: [
    "Hand the shop over",
    "Shop übergeben",
    "Remettre la boutique",
    "Entregar la tienda",
  ],
  handOverConsequence: [
    "After this the shop never opens here again.",
    "Danach öffnet der Shop hier nie wieder.",
    "Ensuite, la boutique ne rouvrira plus jamais ici.",
    "Después, la tienda no volverá a abrir aquí.",
  ],
  openingCode: [
    "Opening code for the target",
    "Öffnungscode für das Ziel",
    "Code d’ouverture pour la destination",
    "Código de apertura para el destino",
  ],
  openingCodeHint: [
    "The operator of the target opens the shop with it.",
    "Damit öffnet der Betreiber des Ziels den Shop.",
    "L’exploitant de la destination ouvre la boutique avec ce code.",
    "Con él, el operador del destino abre la tienda.",
  ],
  copyUntil: [
    "The locked copy stays here until {date}. Point the address and the webhooks to the target before that.",
    "Die gesperrte Kopie bleibt hier bis {date}. Stelle Adresse und Webhooks vorher auf das Ziel um.",
    "La copie verrouillée reste ici jusqu’au {date}. Dirigez l’adresse et les webhooks vers la destination avant cette date.",
    "La copia bloqueada permanece aquí hasta el {date}. Apunta antes la dirección y los webhooks al destino.",
  ],
  deletion: [
    "Deleted on {date}: {rows} rows in {tables} tables. None is left.",
    "Gelöscht am {date}: {rows} Zeilen in {tables} Tabellen. Keine ist übrig.",
    "Supprimée le {date} : {rows} lignes dans {tables} tables. Il n’en reste aucune.",
    "Borrada el {date}: {rows} filas en {tables} tablas. No queda ninguna.",
  ],
  stayed: [
    "What stayed behind",
    "Was zurückgeblieben ist",
    "Ce qui est resté",
    "Lo que se quedó",
  ],
  stayedHint: [
    "The shop arrived from another installation. Connect these again. Nothing goes through a payment provider before its account is connected.",
    "Der Shop kam von einer anderen Installation. Verbinde diese Dinge neu. Über einen Zahlungsanbieter läuft nichts, bevor sein Konto verbunden ist.",
    "La boutique vient d’une autre installation. Reconnectez ces éléments. Rien ne passe par un prestataire de paiement tant que son compte n’est pas connecté.",
    "La tienda llegó de otra instalación. Vuelve a conectar estos elementos. Nada pasa por un proveedor de pagos hasta que su cuenta esté conectada.",
  ],
  kind_payment: [
    "Payment account",
    "Zahlungskonto",
    "Compte de paiement",
    "Cuenta de pagos",
  ],
  kind_secret: [
    "Secret of an app",
    "Geheimnis einer App",
    "Secret d’une application",
    "Secreto de una aplicación",
  ],
  kind_connector: ["Connection", "Verbindung", "Connexion", "Conexión"],
  kind_webhook: [
    "Webhook secret",
    "Webhook-Geheimnis",
    "Secret de webhook",
    "Secreto de webhook",
  ],
  kind_key: [
    "Integration key",
    "Integrationsschlüssel",
    "Clé d’intégration",
    "Clave de integración",
  ],
  kind_client: [
    "OAuth client",
    "OAuth-Client",
    "Client OAuth",
    "Cliente OAuth",
  ],
  kind_person: ["Person", "Person", "Personne", "Persona"],
  kind_mandate: ["Mandate", "Vollmacht", "Mandat", "Mandato"],
  kind_page: [
    "Generated page",
    "Generierte Seite",
    "Page générée",
    "Página generada",
  ],
  kind_address: ["Address", "Adresse", "Adresse", "Dirección"],
  kind_sandbox: [
    "Test environment",
    "Testumgebung",
    "Environnement de test",
    "Entorno de prueba",
  ],
  connected: ["Connected", "Verbunden", "Connecté", "Conectado"],
  missing: ["To do", "Offen", "À faire", "Pendiente"],
  ifNeeded: [
    "Set up anew if you need it",
    "Bei Bedarf neu einrichten",
    "À recréer si besoin",
    "Crear de nuevo si hace falta",
  ],
  buildPages: [
    "Build the pages",
    "Seiten bauen",
    "Construire les pages",
    "Construir las páginas",
  ],
  pagesBuilt: [
    "{count} pages are built. Each one goes live after its check.",
    "{count} Seiten sind gebaut. Jede geht nach ihrer Prüfung live.",
    "{count} pages sont construites. Chacune est publiée après sa vérification.",
    "{count} páginas construidas. Cada una se publica tras su comprobación.",
  ],
  moving: [
    "Moving shops",
    "Umziehende Shops",
    "Boutiques en déménagement",
    "Tiendas en traslado",
  ],
  movingHint: [
    "Shops that come here from another installation, and shops that leave this one.",
    "Shops, die von einer anderen Installation kommen, und Shops, die diese verlassen.",
    "Boutiques qui arrivent d’une autre installation et boutiques qui quittent celle-ci.",
    "Tiendas que llegan de otra instalación y tiendas que dejan esta.",
  ],
  ownKey: [
    "Key of this installation",
    "Schlüssel dieser Installation",
    "Clé de cette installation",
    "Clave de esta instalación",
  ],
  ownKeyHint: [
    "Give it to the owner of the shop that moves here. The archive can be opened only here.",
    "Gib ihn dem Inhaber des Shops, der hierher zieht. Das Archiv lässt sich nur hier öffnen.",
    "Transmettez-la au propriétaire de la boutique qui arrive. L’archive ne s’ouvre qu’ici.",
    "Dásela al propietario de la tienda que llega. El archivo solo se abre aquí.",
  ],
  takeIn: [
    "Take a shop in",
    "Shop aufnehmen",
    "Accueillir une boutique",
    "Recibir una tienda",
  ],
  ownerEmail: [
    "E-mail address of the owner here",
    "E-Mail-Adresse des Inhabers hier",
    "Adresse e-mail du propriétaire ici",
    "Correo del propietario aquí",
  ],
  ownerEmailHint: [
    "An existing account of this installation.",
    "Ein bestehendes Konto dieser Installation.",
    "Un compte existant de cette installation.",
    "Una cuenta existente de esta instalación.",
  ],
  send: [
    "Send and check",
    "Senden und prüfen",
    "Envoyer et vérifier",
    "Enviar y comprobar",
  ],
  progress: [
    "Part {done} of {all} is here",
    "Teil {done} von {all} ist da",
    "Partie {done} sur {all} reçue",
    "Parte {done} de {all} recibida",
  ],
  notAnArchive: [
    "This file is not the archive of a shop.",
    "Diese Datei ist nicht das Archiv eines Shops.",
    "Ce fichier n’est pas l’archive d’une boutique.",
    "Este archivo no contiene una tienda.",
  ],
  sourceCode: [
    "Opening code of the source",
    "Öffnungscode der Quelle",
    "Code d’ouverture de l’origine",
    "Código de apertura del origen",
  ],
  sourceCodeHint: [
    "The source shows it once its owner has entered the arrival code there.",
    "Die Quelle zeigt ihn, sobald der Inhaber dort den Ankunftscode eingegeben hat.",
    "L’origine l’affiche dès que le propriétaire y a saisi le code d’arrivée.",
    "El origen lo muestra cuando el propietario ha introducido allí el código de llegada.",
  ],
  showArrivalCode: [
    "Arrival code for the source",
    "Ankunftscode für die Quelle",
    "Code d’arrivée pour l’origine",
    "Código de llegada para el origen",
  ],
  showArrivalCodeHint: [
    "Give it to the owner. Until they enter it at the source, the shop can still be taken back there.",
    "Gib ihn dem Inhaber. Bis er ihn an der Quelle eingibt, lässt sich der Umzug dort noch zurücknehmen.",
    "Transmettez-le au propriétaire. Tant qu’il ne l’a pas saisi à l’origine, le déménagement peut y être annulé.",
    "Dáselo al propietario. Hasta que lo introduzca en el origen, allí aún se puede anular el traslado.",
  ],
  openShop: [
    "Open the shop",
    "Shop öffnen",
    "Ouvrir la boutique",
    "Abrir la tienda",
  ],
  discard: [
    "Remove the arrived shop",
    "Angekommenen Shop entfernen",
    "Retirer la boutique arrivée",
    "Eliminar la tienda recibida",
  ],
  noMoves: [
    "No shop is moving.",
    "Kein Shop zieht um.",
    "Aucune boutique ne déménage.",
    "No hay tiendas en traslado.",
  ],
} as const;
export type MoveWord = keyof typeof moveWords;
/** What is known about the copy a shop leaves behind. */
export type LockedCopy = {
  deleteAfter: string | null;
  deletedAt: string | null;
  deletion: { tables: Record<string, number> } | null;
};
const states = [
  "freezing",
  "packing",
  "ready",
  "confirmed",
  "deleting",
  "deleted",
  "cancelled",
  "failed",
  "receiving",
  "checking",
  "arrived",
  "open",
  "refused",
  "discarded",
] as const satisfies readonly MoveWord[];
/** The word for a state the server names; an unknown one stays as it is. */
export function useMoveText() {
  const { locale, date, number } = useLocale();
  const index =
    ({ en: 0, de: 1, fr: 2, es: 3 } as Record<string, number>)[
      locale.split("-")[0]
    ] ?? 0;
  const m = (key: MoveWord, values: Record<string, string | number> = {}) =>
    Object.entries(values).reduce<string>(
      (text, [name, value]) => text.replaceAll(`{${name}}`, String(value)),
      moveWords[key][index],
    );
  const known = (word: string): MoveWord | undefined =>
    word in moveWords ? (word as MoveWord) : undefined;
  return {
    m,
    /** Until when the locked copy stays, or that it is gone and how much went. */
    copyOf: (move: LockedCopy) => {
      if (move.deletedAt) {
        const held = Object.values(move.deletion?.tables ?? {});
        return m("deletion", {
          date: date(move.deletedAt),
          rows: number(held.reduce((sum, rows) => sum + rows, 0)),
          tables: number(held.length),
        });
      }
      return move.deleteAfter
        ? m("copyUntil", { date: date(move.deleteAfter) })
        : undefined;
    },
    stateOf: (state: string) =>
      (states as readonly string[]).includes(state)
        ? m(state as MoveWord)
        : state,
    kindOf: (kind: string) => {
      const word = known(`kind_${kind}`);
      return word ? m(word) : kind;
    },
    sectionOf: (section: string) => {
      const word = known(section);
      return word ? m(word) : section;
    },
  };
}
