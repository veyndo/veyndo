//! Interface text of generated Glass experiences in English, German, Spanish and French. Four columns per entry, so no language can be left out.
use serde_json::{Map, Value, json};

/// Column order of every table below.
pub const LANGUAGES: [&str; 4] = ["en", "de", "es", "fr"];
type Row = (&'static str, [&'static str; 4]);

const LABELS: &[Row] = &[
    (
        "actionSurface",
        [
            "Available actions",
            "Verfügbare Aktionen",
            "Acciones disponibles",
            "Actions disponibles",
        ],
    ),
    (
        "actionsBound",
        [
            "{count} actions available",
            "{count} Aktionen verfügbar",
            "{count} acciones disponibles",
            "{count} actions disponibles",
        ],
    ),
    (
        "agreement",
        ["Agreement", "Vereinbarung", "Acuerdo", "Accord"],
    ),
    (
        "availableActions",
        [
            "Available actions",
            "Verfügbare Aktionen",
            "Acciones disponibles",
            "Actions disponibles",
        ],
    ),
    ("awaiting", ["Waiting", "Wartet", "En espera", "En attente"]),
    (
        "awaitingAction",
        [
            "No action has run yet.",
            "Noch keine Aktion ausgeführt.",
            "Todavía no se ha ejecutado ninguna acción.",
            "Aucune action exécutée pour le moment.",
        ],
    ),
    (
        "direction",
        ["Direction", "Gestaltung", "Dirección", "Direction"],
    ),
    (
        "dockLabel",
        [
            "Change this design",
            "Diese Gestaltung ändern",
            "Cambiar este diseño",
            "Modifier ce design",
        ],
    ),
    (
        "dockLocked",
        [
            "Locked regions stay",
            "Gesperrte Bereiche bleiben",
            "Las zonas bloqueadas se conservan",
            "Les zones verrouillées restent",
        ],
    ),
    (
        "dockPlaceholder",
        [
            "Describe the change",
            "Änderung beschreiben",
            "Describe el cambio",
            "Décrivez la modification",
        ],
    ),
    (
        "dockPrompt",
        [
            "Requested change",
            "Gewünschte Änderung",
            "Cambio solicitado",
            "Modification demandée",
        ],
    ),
    (
        "dockRegion",
        [
            "Region to change",
            "Zu ändernder Bereich",
            "Zona que se va a cambiar",
            "Zone à modifier",
        ],
    ),
    (
        "dockSubmit",
        ["Propose", "Vorschlagen", "Proponer", "Proposer"],
    ),
    (
        "editProposed",
        [
            "Change proposed",
            "Änderung vorgeschlagen",
            "Cambio propuesto",
            "Modification proposée",
        ],
    ),
    ("error", ["Error", "Fehler", "Error", "Erreur"]),
    ("executed", ["Done", "Ausgeführt", "Ejecutado", "Exécuté"]),
    (
        "experienceStatus",
        [
            "Status of this page",
            "Status dieser Seite",
            "Estado de esta página",
            "État de cette page",
        ],
    ),
    (
        "idempotency",
        ["Reference", "Referenz", "Referencia", "Référence"],
    ),
    (
        "isolation",
        [
            "Runs separately from the shop, without access to your account.",
            "Läuft getrennt vom Shop, ohne Zugriff auf Ihr Konto.",
            "Funciona separado de la tienda, sin acceso a tu cuenta.",
            "Fonctionne séparément de la boutique, sans accès à votre compte.",
        ],
    ),
    (
        "lastTotal",
        [
            "Last total",
            "Letzter Gesamtbetrag",
            "Último total",
            "Dernier total",
        ],
    ),
    (
        "liveCapabilities",
        [
            "ready to use",
            "einsatzbereit",
            "listas para usar",
            "prêtes à l'emploi",
        ],
    ),
    (
        "liveSummary",
        ["Overview", "Übersicht", "Resumen", "Aperçu"],
    ),
    (
        "noActions",
        [
            "Nothing can be done here right now.",
            "Hier ist im Moment nichts möglich.",
            "Ahora no hay nada que hacer aquí.",
            "Aucune action possible pour le moment.",
        ],
    ),
    (
        "noAgreement",
        [
            "No agreement yet",
            "Noch keine Vereinbarung",
            "Aún no hay acuerdo",
            "Pas encore d'accord",
        ],
    ),
    (
        "protectedKept",
        [
            "kept on every rebuild",
            "bleiben bei jedem Neubau",
            "se conservan en cada compilación",
            "conservées à chaque reconstruction",
        ],
    ),
    (
        "protectedRegions",
        [
            "Protected regions",
            "Geschützte Bereiche",
            "Zonas protegidas",
            "Zones protégées",
        ],
    ),
    ("quoteId", ["Quote", "Angebot", "Presupuesto", "Devis"]),
    (
        "rawReceipt",
        [
            "Technical receipt",
            "Technischer Beleg",
            "Recibo técnico",
            "Reçu technique",
        ],
    ),
    ("ready", ["Ready", "Bereit", "Listo", "Prêt"]),
    ("receiptHeading", ["Receipt", "Beleg", "Recibo", "Reçu"]),
    (
        "receiptHint",
        [
            "The confirmed result of your last action appears here.",
            "Hier erscheint das bestätigte Ergebnis Ihrer letzten Aktion.",
            "Aquí aparece el resultado confirmado de tu última acción.",
            "Le résultat confirmé de votre dernière action s'affiche ici.",
        ],
    ),
    ("receiptRegion", ["Receipt", "Beleg", "Recibo", "Reçu"]),
    (
        "reloadedFromServer",
        [
            "Read again from the server",
            "Vom Server neu gelesen",
            "Leído de nuevo del servidor",
            "Relu depuis le serveur",
        ],
    ),
    ("running", ["Running", "Läuft", "En curso", "En cours"]),
    ("source", ["Source", "Quelle", "Fuente", "Source"]),
    ("status", ["Status", "Status", "Estado", "Statut"]),
    ("synced", ["Up to date", "Aktuell", "Actualizado", "À jour"]),
    ("total", ["Total", "Gesamt", "Total", "Total"]),
    (
        "unavailable",
        [
            "Not available right now",
            "Im Moment nicht verfügbar",
            "No disponible en este momento",
            "Indisponible pour le moment",
        ],
    ),
    (
        "unavailableReason",
        [
            "This action needs an earlier step or is not open to you at the moment.",
            "Diese Aktion braucht einen vorherigen Schritt oder ist für Sie gerade nicht offen.",
            "Esta acción requiere un paso previo o no está abierta para ti en este momento.",
            "Cette action nécessite une étape préalable ou ne vous est pas ouverte pour le moment.",
        ],
    ),
    (
        "verified",
        ["Confirmed", "Bestätigt", "Confirmado", "Confirmé"],
    ),
    (
        "visualDirection",
        [
            "visual direction",
            "visuelle Richtung",
            "dirección visual",
            "direction visuelle",
        ],
    ),
    (
        "workspace",
        [
            "What would you like to do?",
            "Was möchten Sie tun?",
            "¿Qué quieres hacer?",
            "Que souhaitez-vous faire ?",
        ],
    ),
];

const VERBS: &[Row] = &[
    (
        "approve_mandate_action",
        ["Approve", "Freigeben", "Aprobar", "Approuver"],
    ),
    (
        "close_billing_period",
        [
            "Close billing period",
            "Abrechnungszeitraum schließen",
            "Cerrar período de facturación",
            "Clôturer la période de facturation",
        ],
    ),
    (
        "commit_agreement",
        [
            "Commit agreement",
            "Vereinbarung abschließen",
            "Cerrar acuerdo",
            "Conclure l'accord",
        ],
    ),
    (
        "discover_offers",
        [
            "Browse offers",
            "Angebote ansehen",
            "Ver ofertas",
            "Voir les offres",
        ],
    ),
    (
        "inspect_action_space",
        [
            "Show possible actions",
            "Mögliche Aktionen anzeigen",
            "Mostrar acciones posibles",
            "Afficher les actions possibles",
        ],
    ),
    (
        "propose_amendment",
        [
            "Propose amendment",
            "Änderung vorschlagen",
            "Proponer modificación",
            "Proposer un avenant",
        ],
    ),
    (
        "read_ledger_statement",
        [
            "Show statement",
            "Kontoauszug anzeigen",
            "Ver extracto",
            "Afficher le relevé",
        ],
    ),
    (
        "record_meter_reading",
        [
            "Record meter reading",
            "Zählerstand erfassen",
            "Registrar lectura",
            "Saisir un relevé",
        ],
    ),
    (
        "request_quote",
        [
            "Request quote",
            "Angebot anfordern",
            "Solicitar presupuesto",
            "Demander un devis",
        ],
    ),
    (
        "reserve_allocation",
        ["Reserve", "Reservieren", "Reservar", "Réserver"],
    ),
    (
        "submit_attestation",
        [
            "Confirm fulfillment",
            "Erfüllung bestätigen",
            "Confirmar cumplimiento",
            "Confirmer l'exécution",
        ],
    ),
];

const FIELDS: &[Row] = &[
    (
        "agreementId",
        [
            "Agreement number",
            "Vereinbarungsnummer",
            "Número de acuerdo",
            "Numéro d'accord",
        ],
    ),
    (
        "amendmentId",
        [
            "Amendment number",
            "Änderungsnummer",
            "Número de modificación",
            "Numéro d'avenant",
        ],
    ),
    (
        "amountMinor",
        [
            "Amount in smallest unit",
            "Betrag in kleinster Einheit",
            "Importe en la unidad mínima",
            "Montant en plus petite unité",
        ],
    ),
    (
        "attestationType",
        [
            "Kind of confirmation",
            "Art der Bestätigung",
            "Tipo de confirmación",
            "Type de confirmation",
        ],
    ),
    ("currency", ["Currency", "Währung", "Moneda", "Devise"]),
    (
        "effectId",
        [
            "Effect number",
            "Vorgangsnummer",
            "Número de efecto",
            "Numéro d'effet",
        ],
    ),
    (
        "mandateId",
        [
            "Mandate number",
            "Vollmachtsnummer",
            "Número de mandato",
            "Numéro de mandat",
        ],
    ),
    (
        "obligationId",
        [
            "Obligation number",
            "Nummer der Verpflichtung",
            "Número de obligación",
            "Numéro d'obligation",
        ],
    ),
    ("offerId", ["Offer", "Angebot", "Oferta", "Offre"]),
    (
        "offerVersion",
        [
            "Offer version",
            "Angebotsversion",
            "Versión de la oferta",
            "Version de l'offre",
        ],
    ),
    (
        "periodKey",
        [
            "Billing period",
            "Abrechnungszeitraum",
            "Período de facturación",
            "Période de facturation",
        ],
    ),
    ("poolId", ["Resource", "Ressource", "Recurso", "Ressource"]),
    ("quantity", ["Quantity", "Menge", "Cantidad", "Quantité"]),
    (
        "quoteId",
        [
            "Quote number",
            "Angebotsnummer",
            "Número de presupuesto",
            "Numéro de devis",
        ],
    ),
    (
        "selectionKey",
        ["Selection", "Auswahl", "Selección", "Sélection"],
    ),
    (
        "taxBps",
        [
            "Tax in hundredths of a percent",
            "Steuer in Hundertstelprozent",
            "Impuesto en centésimas de punto",
            "Taxe en centièmes de pour cent",
        ],
    ),
    (
        "timeEpochSecs",
        [
            "Time (Unix seconds)",
            "Zeitpunkt (Unix-Sekunden)",
            "Hora (segundos Unix)",
            "Heure (secondes Unix)",
        ],
    ),
    (
        "ttlSeconds",
        [
            "Held for (seconds)",
            "Reserviert für (Sekunden)",
            "Reservado durante (segundos)",
            "Réservé pendant (secondes)",
        ],
    ),
    (
        "unitMinor",
        [
            "Unit price in smallest unit",
            "Einzelpreis in kleinster Einheit",
            "Precio unitario en la unidad mínima",
            "Prix unitaire en plus petite unité",
        ],
    ),
    (
        "usageUnits",
        ["Usage", "Verbrauch", "Consumo", "Consommation"],
    ),
    (
        "valuationPortId",
        [
            "Price calculation",
            "Preisberechnung",
            "Cálculo del precio",
            "Calcul du prix",
        ],
    ),
];

const REGIONS: &[Row] = &[
    ("actions", ["Actions", "Aktionen", "Acciones", "Actions"]),
    (
        "brandHero",
        ["Introduction", "Einleitung", "Introducción", "Introduction"],
    ),
    ("headline", ["Headline", "Überschrift", "Titular", "Titre"]),
    ("overview", ["Overview", "Übersicht", "Resumen", "Aperçu"]),
    ("receipt", ["Receipt", "Beleg", "Recibo", "Reçu"]),
];

const DIRECTIONS: &[Row] = &[
    (
        "editorial",
        ["Editorial", "Redaktionell", "Editorial", "Éditoriale"],
    ),
    (
        "expressive",
        ["Expressive", "Ausdrucksstark", "Expresiva", "Expressive"],
    ),
    (
        "utilitarian",
        ["Practical", "Sachlich", "Práctica", "Pratique"],
    ),
];

const SURFACES: &[Row] = &[
    (
        "admin",
        [
            "Administration",
            "Verwaltung",
            "Administración",
            "Administration",
        ],
    ),
    (
        "embed",
        ["Embedded", "Eingebettet", "Integrada", "Intégrée"],
    ),
    ("storefront", ["Shop", "Shop", "Tienda", "Boutique"]),
];

/// Language of one experience: the tag for the document and the column of its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlassLanguage {
    pub tag: String,
    column: usize,
}

impl GlassLanguage {
    /// The tag as it may stand in a document; anything malformed becomes English.
    pub fn document_tag(tag: &str) -> String {
        let tag = tag.trim().replace('_', "-");
        let well_formed = tag.len() <= 12
            && tag
                .split('-')
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric()));
        if well_formed {
            tag
        } else {
            LANGUAGES[0].into()
        }
    }

    /// Reads a language tag such as `de` or `de-CH`. Languages without a translation use English throughout.
    pub fn of(tag: &str) -> Self {
        let tag = Self::document_tag(tag);
        let primary = tag.split('-').next().unwrap_or("").to_ascii_lowercase();
        match LANGUAGES.iter().position(|l| *l == primary) {
            Some(column) => Self { tag, column },
            None => Self {
                tag: LANGUAGES[0].into(),
                column: 0,
            },
        }
    }

    fn pick(&self, rows: &[Row], key: &str) -> Option<&'static str> {
        rows.iter()
            .find(|(name, _)| *name == key)
            .map(|(_, text)| text[self.column])
    }

    pub fn direction(&self, id: &str) -> Option<&'static str> {
        self.pick(DIRECTIONS, id)
    }

    pub fn surface(&self, id: &str) -> Option<&'static str> {
        self.pick(SURFACES, id)
    }

    /// Every fixed label of the page.
    pub fn labels(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        let column = self.column;
        LABELS.iter().map(move |(key, text)| (*key, text[column]))
    }

    /// The text the runtime in the page needs.
    pub fn runtime_text(&self) -> Value {
        let table = |rows: &[Row]| -> Value {
            rows.iter()
                .map(|(key, text)| ((*key).to_string(), Value::from(text[self.column])))
                .collect::<Map<_, _>>()
                .into()
        };
        json!({
            "lang": self.tag,
            "labels": table(LABELS),
            "verbs": table(VERBS),
            "fields": table(FIELDS),
            "regions": table(REGIONS),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{DIRECTIONS, FIELDS, GlassLanguage, LABELS, REGIONS, SURFACES, VERBS};
    use std::collections::BTreeSet;

    #[test]
    fn every_entry_is_filled_in_all_four_languages_and_keeps_its_parameters() {
        for rows in [LABELS, VERBS, FIELDS, REGIONS, DIRECTIONS, SURFACES] {
            let keys: BTreeSet<_> = rows.iter().map(|(key, _)| key).collect();
            assert_eq!(keys.len(), rows.len(), "duplicate key");
            for (key, text) in rows {
                assert!(text.iter().all(|t| !t.trim().is_empty()), "{key}");
                let parameters = text.map(|t| t.matches("{count}").count());
                assert!(parameters.iter().all(|n| *n == parameters[0]), "{key}");
            }
        }
    }

    #[test]
    fn page_and_runtime_use_only_known_labels() {
        let known: BTreeSet<_> = LABELS.iter().map(|(key, _)| *key).collect();
        let page = include_str!("../assets/glass/index.html");
        let placeholders = page.split('%').skip(1).step_by(2);
        let runtime = include_str!("../assets/glass/experience.ts");
        let called = runtime
            .split("label(\"")
            .skip(1)
            .chain(
                runtime
                    .split("setStatus(")
                    .skip(1)
                    .filter_map(|s| s.split(')').next()?.split_once(", \""))
                    .map(|(_, rest)| rest),
            )
            .filter_map(|s| s.split('"').next());
        let used: Vec<_> = placeholders
            .chain(called)
            .filter(|k| *k != "lang")
            .collect();
        assert!(used.len() > 40, "{}", used.len());
        for key in used {
            assert!(known.contains(key), "no text for '{key}'");
        }
    }

    #[test]
    fn a_language_without_text_uses_english_and_says_so() {
        assert_eq!(GlassLanguage::of("de-CH").tag, "de-CH");
        assert_eq!(
            GlassLanguage::of("de-CH").runtime_text()["labels"]["total"],
            "Gesamt"
        );
        for tag in ["it-IT", "", "de\"><script>"] {
            assert_eq!(GlassLanguage::of(tag).tag, "en");
        }
    }
}
