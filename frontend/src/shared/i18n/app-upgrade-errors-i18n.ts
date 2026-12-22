/** Native upgrade failures retain specific guidance across consent, Studio and API transports. */
export const appUpgradeErrors: Record<string, readonly string[]> = {
  "Upgrade would invalidate an active payment method; update its configuration first":
    [
      "An enabled payment method needs this provider contract. Disable or reconfigure it in Settings before installing this version.",
      "Eine aktive Zahlungsart benötigt diesen Anbieter. Deaktiviere sie oder passe sie in den Einstellungen an, bevor du diese Version installierst.",
      "Un moyen de paiement actif utilise ce prestataire. Désactivez-le ou adaptez-le dans les paramètres avant l’installation.",
      "Un método de pago activo necesita este proveedor. Desactívalo o ajústalo en Configuración antes de instalar esta versión.",
    ],
  "Upgrade would narrow an active payment method; update its configuration first":
    [
      "This update removes a configured country or currency from an enabled payment method. Adjust its settings first.",
      "Dieses Update entfernt ein konfiguriertes Land oder eine Währung einer aktiven Zahlungsart. Passe zuerst deren Einstellungen an.",
      "Cette mise à jour supprime un pays ou une devise configurés pour un moyen de paiement actif. Adaptez d’abord ses paramètres.",
      "Esta actualización elimina un país o una moneda configurados para un método de pago activo. Ajusta primero su configuración.",
    ],
  "Upgrade would invalidate an active flow; update its action and arguments first":
    [
      "An active flow needs its current action and inputs. Update it under Rules & flows before installing this version.",
      "Ein aktiver Flow benötigt seine bisherige Aktion und Eingaben. Passe ihn unter Regeln & Flows an, bevor du diese Version installierst.",
      "Un workflow actif utilise l’action et ses données actuelles. Modifiez-le dans Règles et workflows avant l’installation.",
      "Un flujo activo necesita su acción y sus datos actuales. Modifícalo en Reglas y flujos antes de instalar esta versión.",
    ],
  "Migration integer conversion failed": [
    "Migration integer conversion failed",
    "Ein gespeicherter Wert lässt sich nicht als ganze Zahl übernehmen. Korrigiere die Daten oder die Migration und prüfe erneut.",
    "Une valeur enregistrée ne peut pas être convertie en entier. Corrigez les données ou la migration.",
    "Un valor guardado no se puede convertir en entero. Corrige los datos o la migración.",
  ],
  "Changing/removing fields requires an explicit schema migration": [
    "Changing/removing fields requires an explicit schema migration",
    "Für geänderte oder entfernte Felder fehlt eine ausdrückliche Datenmigration. Ergänze sie im Datenmodell und prüfe erneut.",
    "Les champs modifiés ou supprimés nécessitent une migration explicite. Ajoutez-la au modèle.",
    "Los campos modificados o eliminados requieren una migración explícita. Añádela al modelo.",
  ],
  "New required field needs a data migration; add it nullable first": [
    "New required field needs a data migration; add it nullable first",
    "Das neue Pflichtfeld benötigt eine Datenmigration. Ergänze gültige Werte oder lege das Feld zunächst optional an.",
    "Le nouveau champ obligatoire nécessite une migration. Ajoutez des valeurs valides ou rendez-le facultatif.",
    "El nuevo campo obligatorio necesita una migración. Añade valores válidos o créalo primero como opcional.",
  ],
  "Upgrade would remove an action used by an active flow": [
    "Upgrade would remove an action used by an active flow",
    "Ein aktiver Flow benötigt diese Aktion. Passe den Flow an oder behalte die Aktion in der neuen App-Version.",
    "Un workflow actif utilise cette action. Modifiez le workflow ou conservez l’action.",
    "Un flujo activo utiliza esta acción. Modifica el flujo o conserva la acción.",
  ],
  "Upgrade would break an active app dependency": [
    "Upgrade would break an active app dependency",
    "Eine andere aktive App benötigt eine kompatible Version. Aktualisiere die abhängige App oder passe diese Version an.",
    "Une autre app active nécessite une version compatible. Mettez-la à jour ou adaptez cette version.",
    "Otra app activa requiere una versión compatible. Actualízala o adapta esta versión.",
  ],
  "Removing models requires an offline migration": [
    "Removing models requires an offline migration",
    "Dieses Datenmodell enthält eine bestehende Struktur. Sein Entfernen benötigt eine gesonderte Migration.",
    "La suppression de ce modèle existant nécessite une migration séparée.",
    "Eliminar este modelo existente requiere una migración independiente.",
  ],
};
/** Refused package changes by the part of the package that has to change; details name every difference. */
export const appSwapErrors: Record<string, readonly string[]> = {
  "/manifest/version": [
    "This version changes something that flows, agents or other apps rely on. Keep it compatible, or give it a new major version such as 2.0.0.",
    "Diese Version ändert etwas, worauf sich Flows, Agenten oder andere Apps verlassen. Halte sie kompatibel oder gib ihr eine neue Hauptversion, zum Beispiel 2.0.0.",
    "Cette version modifie un élément dont dépendent des workflows, des agents ou d’autres apps. Gardez-la compatible ou donnez-lui une nouvelle version majeure, par exemple 2.0.0.",
    "Esta versión cambia algo de lo que dependen flujos, agentes u otras apps. Mantenla compatible o asígnale una nueva versión principal, por ejemplo 2.0.0.",
  ],
  "/contract/provides": [
    "Another active app depends on an interface that would be missing or work differently after this change. Keep a compatible provider active, or update or deactivate the other app first.",
    "Eine andere aktive App braucht eine Schnittstelle, die danach fehlen oder anders funktionieren würde. Lass einen kompatiblen Anbieter aktiv oder aktualisiere oder deaktiviere zuerst die andere App.",
    "Une autre app active dépend d’une interface qui manquerait ou fonctionnerait autrement après cette modification. Gardez un fournisseur compatible actif, ou mettez d’abord à jour ou désactivez l’autre app.",
    "Otra app activa depende de una interfaz que faltaría o funcionaría de otra forma tras este cambio. Mantén activo un proveedor compatible, o actualiza o desactiva antes la otra app.",
  ],
  "/contract/consumes": [
    "This app needs an interface that no active app provides in a suitable version. Install or activate the app that provides it first.",
    "Diese App braucht eine Schnittstelle, die keine aktive App in einer passenden Version bereitstellt. Installiere oder aktiviere zuerst die App, die sie bereitstellt.",
    "Cette app a besoin d’une interface qu’aucune app active ne fournit dans une version adaptée. Installez ou activez d’abord l’app qui la fournit.",
    "Esta app necesita una interfaz que ninguna app activa ofrece en una versión adecuada. Instala o activa antes la app que la ofrece.",
  ],
};
