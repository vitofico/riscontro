import type { Language } from "./data";
const words = {
  revealPassword: ["Mostra password", "Show password", "Mostrar contraseña", "Afficher le mot de passe", "Passwort anzeigen"],
  revoked: [
    "Sessione revocata.",
    "Session revoked.",
    "Sesión revocada.",
    "Session révoquée.",
    "Sitzung beendet.",
  ],
  sessionLoading: [
    "Caricamento sessioni…",
    "Loading sessions…",
    "Cargando sesiones…",
    "Chargement des sessions…",
    "Sitzungen werden geladen…",
  ],
  sessionFailure: [
    "Non è stato possibile aggiornare le sessioni.",
    "Could not refresh sessions.",
    "No se han podido actualizar las sesiones.",
    "Impossible d’actualiser les sessions.",
    "Sitzungen konnten nicht aktualisiert werden.",
  ],
  usernameRequired: [
    "Inserisci il nome utente.",
    "Enter a username.",
    "Introduce un nombre de usuario.",
    "Saisissez un nom d’utilisateur.",
    "Geben Sie einen Benutzernamen ein.",
  ],
  intro: [
    "Una storia, più prospettive.",
    "One story, many perspectives.",
    "Una noticia, muchas perspectivas.",
    "Une histoire, plusieurs points de vue.",
    "Eine Geschichte, viele Perspektiven.",
  ],
  pitch: [
    "Confronta le fonti, segui gli sviluppi e ritrova le tue letture su ogni dispositivo.",
    "Compare sources, follow developments and pick up your reading on any device.",
    "Compara fuentes, sigue la actualidad y retoma tus lecturas en cualquier dispositivo.",
    "Comparez les sources, suivez l’actualité et reprenez votre lecture sur tous vos appareils.",
    "Vergleichen Sie Quellen, verfolgen Sie Entwicklungen und lesen Sie auf jedem Gerät weiter.",
  ],
  login: ["Accedi", "Sign in", "Iniciar sesión", "Se connecter", "Anmelden"],
  register: [
    "Crea un account",
    "Create account",
    "Crear cuenta",
    "Créer un compte",
    "Konto erstellen",
  ],
  username: [
    "Nome utente",
    "Username",
    "Nombre de usuario",
    "Nom d’utilisateur",
    "Benutzername",
  ],
  password: ["Password", "Password", "Contraseña", "Mot de passe", "Passwort"],
  usernameHelp: [
    "Da 3 a 64 caratteri. Inizia con una lettera o cifra. Usa solo lettere latine senza accenti, cifre, punti, trattini e trattini bassi.",
    "3–64 characters. Start with a letter or digit. Use only English letters, digits, periods, hyphens and underscores.",
    "De 3 a 64 caracteres. Empieza por una letra o cifra. Usa solo letras latinas sin acentos, cifras, puntos, guiones y guiones bajos.",
    "De 3 à 64 caractères. Commencez par une lettre ou un chiffre. Utilisez uniquement des lettres anglaises, des chiffres, des points, des tirets et des traits de soulignement.",
    "3 bis 64 Zeichen. Beginnen Sie mit einem Buchstaben oder einer Ziffer. Erlaubt sind nur englische Buchstaben, Ziffern, Punkte, Binde- und Unterstriche.",
  ],
  passwordHelp: [
    "Almeno 12 caratteri, massimo 1024 byte.",
    "At least 12 characters, up to 1024 bytes.",
    "Al menos 12 caracteres, hasta 1024 bytes.",
    "Au moins 12 caractères, 1 024 octets maximum.",
    "Mindestens 12 Zeichen, höchstens 1024 Byte.",
  ],
  confirm: [
    "Conferma password",
    "Confirm password",
    "Confirmar contraseña",
    "Confirmer le mot de passe",
    "Passwort bestätigen",
  ],
  mismatch: [
    "Le password non coincidono.",
    "Passwords do not match.",
    "Las contraseñas no coinciden.",
    "Les mots de passe ne correspondent pas.",
    "Die Passwörter stimmen nicht überein.",
  ],
  oidc: [
    "Continua con Authentik",
    "Continue with Authentik",
    "Continuar con Authentik",
    "Continuer avec Authentik",
    "Weiter mit Authentik",
  ],
  externalHint: [
    "Hai già un account locale? Accedi con la password e collega Authentik dal tuo account. Altrimenti potresti creare un profilo separato.",
    "Already have a local account? Sign in with your password and link Authentik from your account to avoid creating a separate profile.",
    "¿Ya tienes una cuenta local? Accede con tu contraseña y vincula Authentik desde tu cuenta para evitar crear otro perfil.",
    "Vous avez déjà un compte local ? Connectez-vous avec votre mot de passe, puis associez Authentik dans votre compte pour éviter de créer un second profil.",
    "Sie haben bereits ein lokales Konto? Melden Sie sich mit Ihrem Passwort an und verknüpfen Sie Authentik im Konto, um kein zweites Profil anzulegen.",
  ],
  or: ["oppure", "or", "o", "ou", "oder"],
  account: ["Account", "Account", "Cuenta", "Compte", "Konto"],
  exit: ["Esci", "Sign out", "Cerrar sesión", "Se déconnecter", "Abmelden"],
  sessions: [
    "Sessioni attive",
    "Active sessions",
    "Sesiones activas",
    "Sessions actives",
    "Aktive Sitzungen",
  ],
  current: ["In uso", "Current", "Actual", "Actuelle", "Aktuell"],
  expires: ["Scadenza", "Expires", "Caduca", "Expiration", "Ablauf"],
  revoke: ["Revoca", "Revoke", "Revocar", "Révoquer", "Beenden"],
  change: [
    "Modifica password",
    "Change password",
    "Cambiar contraseña",
    "Modifier le mot de passe",
    "Passwort ändern",
  ],
  currentPassword: [
    "Password attuale",
    "Current password",
    "Contraseña actual",
    "Mot de passe actuel",
    "Aktuelles Passwort",
  ],
  newPassword: [
    "Nuova password",
    "New password",
    "Nueva contraseña",
    "Nouveau mot de passe",
    "Neues Passwort",
  ],
  changed: [
    "Password aggiornata. Le altre sessioni sono state revocate.",
    "Password changed. Other sessions were revoked.",
    "Contraseña actualizada. Las otras sesiones se han revocado.",
    "Mot de passe modifié. Les autres sessions ont été révoquées.",
    "Passwort geändert. Andere Sitzungen wurden beendet.",
  ],
  link: [
    "Collega Authentik",
    "Link Authentik",
    "Vincular Authentik",
    "Associer Authentik",
    "Authentik verknüpfen",
  ],
  connected: [
    "Authentik collegato",
    "Authentik linked",
    "Authentik vinculado",
    "Authentik associé",
    "Authentik verknüpft",
  ],
  sync: [
    "Preferenze sincronizzate",
    "Synced preferences",
    "Preferencias sincronizadas",
    "Préférences synchronisées",
    "Synchronisierte Einstellungen",
  ],
  syncNote: [
    "Salvati, seguiti, regole, frasi monitorate, paesi, lingua e cronologia si sincronizzano con il tuo account. I punteggi degli interessi restano nel browser.",
    "Bookmarks, follows, rules, watched phrases, countries, language and reading history sync with your account. Interest scores stay in this browser.",
    "Los guardados, seguimientos, reglas, frases seguidas, países, idioma e historial se sincronizan con tu cuenta. Las puntuaciones de interés se quedan en este navegador.",
    "Les favoris, suivis, règles, expressions, pays, langue et historique sont synchronisés avec votre compte. Les scores d’intérêt restent dans ce navigateur.",
    "Lesezeichen, Themen, Regeln, Suchbegriffe, Länder, Sprache und Leseverlauf werden mit Ihrem Konto synchronisiert. Interessenwerte bleiben im Browser.",
  ],
  syncError: [
    "Sincronizzazione non riuscita. Riprova prima di uscire per non perdere le modifiche.",
    "Could not sync. Retry before leaving to avoid losing changes.",
    "No se ha podido sincronizar. Vuelve a intentarlo antes de salir para no perder los cambios.",
    "Échec de la synchronisation. Réessayez avant de partir pour ne pas perdre vos modifications.",
    "Synchronisierung fehlgeschlagen. Versuchen Sie es vor dem Verlassen erneut, um Änderungen zu behalten.",
  ],
  unsaved: [
    "Le ultime modifiche a salvati, seguiti o preferenze non sono ancora nel tuo account. Se esci ora le perdi. Uscire comunque?",
    "Your latest changes to saved stories, follows or preferences are not in your account yet. Signing out now loses them. Sign out anyway?",
    "Los últimos cambios en guardados, seguimientos o preferencias aún no están en tu cuenta. Si cierras sesión ahora, los perderás. ¿Cerrar sesión de todos modos?",
    "Vos derniers changements de favoris, de suivis ou de préférences ne sont pas encore dans votre compte. Vous les perdrez en vous déconnectant. Se déconnecter quand même ?",
    "Ihre letzten Änderungen an Lesezeichen, verfolgten Themen oder Einstellungen sind noch nicht in Ihrem Konto. Beim Abmelden gehen sie verloren. Trotzdem abmelden?",
  ],
  syncing: [
    "Sincronizzazione…",
    "Syncing…",
    "Sincronizando…",
    "Synchronisation…",
    "Wird synchronisiert…",
  ],
  import: [
    "Importa letture precedenti",
    "Import previous reading",
    "Importar lecturas anteriores",
    "Importer les lectures précédentes",
    "Frühere Lesedaten importieren",
  ],
  importNote: [
    "Aggiungi alla tua raccolta i salvati, i seguiti con le relative regole, le frasi monitorate, i paesi e la cronologia del precedente profilo anonimo di questo browser. Procedi solo se il profilo era tuo.",
    "Add bookmarks, follows and their rules, watched phrases, countries and history from this browser’s previous anonymous profile. Continue only if this was your profile.",
    "Añade los guardados, seguimientos con sus reglas, frases seguidas, países e historial del perfil anónimo anterior de este navegador. Continúa solo si el perfil era tuyo.",
    "Ajoutez les favoris, suivis et règles, expressions, pays et historique de l’ancien profil anonyme de ce navigateur. Continuez uniquement s’il s’agissait de votre profil.",
    "Lesezeichen, verfolgte Themen und Regeln, Suchbegriffe, Länder und Verlauf aus dem bisherigen anonymen Browserprofil hinzufügen. Fahren Sie nur fort, wenn dies Ihr Profil war.",
  ],
  imported: [
    "Dati aggiunti.",
    "Reading data added.",
    "Datos añadidos.",
    "Données de lecture ajoutées.",
    "Lesedaten hinzugefügt.",
  ],
  credentials: [
    "Verifica nome utente e password.",
    "Check your username and password.",
    "Comprueba tu nombre de usuario y contraseña.",
    "Vérifiez votre nom d’utilisateur et votre mot de passe.",
    "Prüfen Sie Benutzernamen und Passwort.",
  ],
  wrongPassword: [
    "La password attuale non è corretta.",
    "The current password is not correct.",
    "La contraseña actual no es correcta.",
    "Le mot de passe actuel est incorrect.",
    "Das aktuelle Passwort ist nicht korrekt.",
  ],
  requestFailed: [
    "Richiesta non riuscita. Riprova.",
    "The request failed. Please try again.",
    "No se ha podido completar la solicitud. Vuelve a intentarlo.",
    "La requête a échoué. Réessayez.",
    "Anfrage fehlgeschlagen. Versuchen Sie es erneut.",
  ],
  invalid: [
    "Verifica i dati inseriti.",
    "Check your entries.",
    "Comprueba los datos introducidos.",
    "Vérifiez vos saisies.",
    "Prüfen Sie Ihre Eingaben.",
  ],
  rate_limited: [
    "Troppi tentativi. Attendi prima di riprovare.",
    "Too many attempts. Wait before trying again.",
    "Demasiados intentos. Espera antes de volver a intentarlo.",
    "Trop de tentatives. Patientez avant de réessayer.",
    "Zu viele Versuche. Warten Sie vor dem nächsten Versuch.",
  ],
  unavailable: [
    "Accesso non disponibile. Riprova più tardi.",
    "Sign-in unavailable. Please try again later.",
    "El acceso no está disponible. Vuelve a intentarlo más tarde.",
    "Connexion indisponible. Réessayez plus tard.",
    "Anmeldung nicht verfügbar. Versuchen Sie es später erneut.",
  ],
  taken: [
    "Nome utente non disponibile.",
    "This username is unavailable.",
    "Nombre de usuario no disponible.",
    "Ce nom d’utilisateur est indisponible.",
    "Dieser Benutzername ist nicht verfügbar.",
  ],
  expired: [
    "Richiesta scaduta. Riprova.",
    "Request expired. Please try again.",
    "Solicitud caducada. Vuelve a intentarlo.",
    "Requête expirée. Réessayez.",
    "Anfrage abgelaufen. Versuchen Sie es erneut.",
  ],
  linked: [
    "Identità già collegata a un altro account.",
    "This identity is already linked to another account.",
    "Esta identidad ya está vinculada a otra cuenta.",
    "Cette identité est déjà liée à un autre compte.",
    "Diese Identität ist bereits mit einem anderen Konto verknüpft.",
  ],
  denied: [
    "Accesso con Authentik non riuscito.",
    "Could not sign in with Authentik.",
    "No se ha podido acceder con Authentik.",
    "Connexion à Authentik impossible.",
    "Anmeldung mit Authentik fehlgeschlagen.",
  ],
};
export type AuthLabel = keyof typeof words;
export const authText = (lang: Language) => (k: AuthLabel) =>
  words[k][{ it: 0, en: 1, es: 2, fr: 3, de: 4 }[lang]];
/** Inside the account sheet the reader is signed in and types only a password. */
export function authFailure(error: unknown, signedIn = false): AuthLabel {
  const message = error instanceof Error ? error.message : "";
  switch (message) {
    case "credentials":
      return signedIn ? "wrongPassword" : message;
    case "invalid":
    case "rate_limited":
    case "taken":
    case "expired":
    case "linked":
    case "denied":
      return message;
    default:
      return signedIn ? "requestFailed" : "unavailable";
  }
}
