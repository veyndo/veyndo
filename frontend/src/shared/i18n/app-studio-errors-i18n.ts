/** Refusals of App Studio builds and releases by kind and part of the package, so the merchant reads what to do next. */
export const appStudioErrors: Record<string, readonly string[]> = {
  "conflict /reviews": [
    "This app version needs five passed reviews before it goes live. Start the open ones under App Studio → Versions & releases, then release again.",
    "Diese App-Version braucht fünf bestandene Prüfungen, bevor sie live geht. Starte die offenen unter App Studio → Versionen & Releases und veröffentliche dann erneut.",
    "Cette version de l’app doit réussir cinq contrôles avant sa mise en ligne. Lancez ceux qui manquent dans App Studio → Versions et publications, puis publiez à nouveau.",
    "Esta versión de la app necesita cinco revisiones superadas antes de publicarse. Inicia las pendientes en App Studio → Versiones y publicaciones y publica de nuevo.",
  ],
  "conflict /manifest": [
    "This app is developed in App Studio. Save the changed definition there as a version and have it reviewed before you install it.",
    "Diese App wird im App Studio entwickelt. Speichere die geänderte Definition dort als Version und lass sie prüfen, bevor du sie installierst.",
    "Cette app est développée dans App Studio. Enregistrez-y la définition modifiée comme version et faites-la contrôler avant de l’installer.",
    "Esta app se desarrolla en App Studio. Guarda allí la definición modificada como versión y haz que se revise antes de instalarla.",
  ],
  "conflict /capability/examples": [
    "Only a person can change or remove the examples of a rule. Sign in with your own account and change them in App Studio.",
    "Nur ein Mensch kann die Beispiele einer Regel ändern oder entfernen. Melde dich mit deinem eigenen Konto an und ändere sie im App Studio.",
    "Seule une personne peut modifier ou supprimer les exemples d’une règle. Connectez-vous avec votre propre compte et modifiez-les dans App Studio.",
    "Solo una persona puede cambiar o quitar los ejemplos de una regla. Inicia sesión con tu propia cuenta y cámbialos en App Studio.",
  ],
  "validation_error /capability/examples": [
    "No program met every example of this rule, so nothing was saved. Describe the rule more precisely or choose another model.",
    "Kein Programm hat alle Beispiele dieser Regel erfüllt, deshalb wurde nichts gespeichert. Beschreibe die Regel genauer oder wähle ein anderes Modell.",
    "Aucun programme n’a respecté tous les exemples de cette règle ; rien n’a été enregistré. Décrivez la règle plus précisément ou choisissez un autre modèle.",
    "Ningún programa cumplió todos los ejemplos de esta regla, así que no se guardó nada. Describe la regla con más precisión o elige otro modelo.",
  ],
  "validation_error /commerceHooks/program": [
    "The module does not belong to the program shown, or the program is too long. Build the program again before saving.",
    "Das Modul gehört nicht zum gezeigten Programm, oder das Programm ist zu lang. Baue das Programm vor dem Speichern neu.",
    "Le module ne correspond pas au programme affiché, ou le programme est trop long. Reconstruisez le programme avant d’enregistrer.",
    "El módulo no corresponde al programa mostrado, o el programa es demasiado largo. Vuelve a compilar el programa antes de guardar.",
  ],
  "temporarily_unavailable /commerceHooks/program": [
    "No page verifier is working for this shop, so the program could not be built. Ask the operator to start it, then try again.",
    "Für diesen Shop arbeitet kein Seitenprüfer, deshalb konnte das Programm nicht gebaut werden. Bitte den Betreiber, ihn zu starten, und versuche es erneut.",
    "Aucun vérificateur de pages ne travaille pour cette boutique ; le programme n’a pas pu être construit. Demandez à l’exploitant de le lancer, puis réessayez.",
    "Ningún verificador de páginas trabaja para esta tienda, así que no se pudo compilar el programa. Pide al operador que lo inicie y vuelve a intentarlo.",
  ],
  "temporarily_unavailable /commerceHooks/program/build": [
    "The page verifier is still building this program. Build it again in a moment to get the result.",
    "Der Seitenprüfer baut dieses Programm noch. Baue es gleich noch einmal, um das Ergebnis zu bekommen.",
    "Le vérificateur de pages construit encore ce programme. Relancez la construction dans un instant pour obtenir le résultat.",
    "El verificador de páginas aún está compilando este programa. Vuelve a compilarlo en un momento para obtener el resultado.",
  ],
};
