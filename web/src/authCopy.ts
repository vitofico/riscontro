import type { Language } from "./data";
const words = {
  revoked: ["Sessione revocata.", "Session revoked.", "Sesión revocada."],
  sessionLoading: [
    "Caricamento sessioni…",
    "Loading sessions…",
    "Cargando sesiones…",
  ],
  sessionFailure: [
    "Non è stato possibile aggiornare le sessioni.",
    "Could not refresh sessions.",
    "No se han podido actualizar las sesiones.",
  ],
  usernameRequired: [
    "Inserisci il nome utente.",
    "Enter a username.",
    "Introduce un nombre de usuario.",
  ],
  intro: [
    "Una storia, più prospettive.",
    "One story, many perspectives.",
    "Una noticia, muchas perspectivas.",
  ],
  pitch: [
    "Confronta le fonti, segui gli sviluppi e ritrova le tue letture su ogni dispositivo.",
    "Compare sources, follow developments and pick up your reading on any device.",
    "Compara fuentes, sigue la actualidad y retoma tus lecturas en cualquier dispositivo.",
  ],
  login: ["Accedi", "Sign in", "Iniciar sesión"],
  register: ["Crea un account", "Create account", "Crear cuenta"],
  username: ["Nome utente", "Username", "Nombre de usuario"],
  password: ["Password", "Password", "Contraseña"],
  usernameHelp: [
    "Da 3 a 64 caratteri. Inizia con una lettera o cifra. Usa solo lettere latine senza accenti, cifre, punti, trattini e trattini bassi.",
    "3–64 characters. Start with a letter or digit. Use only English letters, digits, periods, hyphens and underscores.",
    "De 3 a 64 caracteres. Empieza por una letra o cifra. Usa solo letras latinas sin acentos, cifras, puntos, guiones y guiones bajos.",
  ],
  passwordHelp: [
    "Almeno 12 caratteri, massimo 1024 byte.",
    "At least 12 characters, up to 1024 bytes.",
    "Al menos 12 caracteres, hasta 1024 bytes.",
  ],
  confirm: ["Conferma password", "Confirm password", "Confirmar contraseña"],
  mismatch: [
    "Le password non coincidono.",
    "Passwords do not match.",
    "Las contraseñas no coinciden.",
  ],
  oidc: [
    "Continua con Authentik",
    "Continue with Authentik",
    "Continuar con Authentik",
  ],
  externalHint: [
    "Hai già un account locale? Accedi con la password e collega Authentik dal tuo account. Altrimenti potresti creare un profilo separato.",
    "Already have a local account? Sign in with your password and link Authentik from your account to avoid creating a separate profile.",
    "¿Ya tienes una cuenta local? Accede con tu contraseña y vincula Authentik desde tu cuenta para evitar crear otro perfil.",
  ],
  or: ["oppure", "or", "o"],
  account: ["Account", "Account", "Cuenta"],
  exit: ["Esci", "Sign out", "Cerrar sesión"],
  sessions: ["Sessioni attive", "Active sessions", "Sesiones activas"],
  current: ["In uso", "Current", "Actual"],
  expires: ["Scadenza", "Expires", "Caduca"],
  revoke: ["Revoca", "Revoke", "Revocar"],
  change: ["Modifica password", "Change password", "Cambiar contraseña"],
  currentPassword: [
    "Password attuale",
    "Current password",
    "Contraseña actual",
  ],
  newPassword: ["Nuova password", "New password", "Nueva contraseña"],
  changed: [
    "Password aggiornata. Le altre sessioni sono state revocate.",
    "Password changed. Other sessions were revoked.",
    "Contraseña actualizada. Las otras sesiones se han revocado.",
  ],
  link: ["Collega Authentik", "Link Authentik", "Vincular Authentik"],
  connected: ["Authentik collegato", "Authentik linked", "Authentik vinculado"],
  sync: [
    "Preferenze sincronizzate",
    "Synced preferences",
    "Preferencias sincronizadas",
  ],
  syncNote: [
    "Salvati, seguiti, regole, frasi monitorate, paesi, lingua e cronologia si sincronizzano con il tuo account. I punteggi degli interessi restano nel browser.",
    "Bookmarks, follows, rules, watched phrases, countries, language and reading history sync with your account. Interest scores stay in this browser.",
    "Los guardados, seguimientos, reglas, frases seguidas, países, idioma e historial se sincronizan con tu cuenta. Las puntuaciones de interés se quedan en este navegador.",
  ],
  syncError: [
    "Sincronizzazione non riuscita. Riprova prima di uscire per non perdere le modifiche.",
    "Could not sync. Retry before leaving to avoid losing changes.",
    "No se ha podido sincronizar. Vuelve a intentarlo antes de salir para no perder los cambios.",
  ],
  syncing: ["Sincronizzazione…", "Syncing…", "Sincronizando…"],
  import: [
    "Importa letture precedenti",
    "Import previous reading",
    "Importar lecturas anteriores",
  ],
  importNote: [
    "Aggiungi alla tua raccolta i salvati, i seguiti con le relative regole, le frasi monitorate, i paesi e la cronologia del precedente profilo anonimo di questo browser. Procedi solo se il profilo era tuo.",
    "Add bookmarks, follows and their rules, watched phrases, countries and history from this browser’s previous anonymous profile. Continue only if this was your profile.",
    "Añade los guardados, seguimientos con sus reglas, frases seguidas, países e historial del perfil anónimo anterior de este navegador. Continúa solo si el perfil era tuyo.",
  ],
  imported: ["Dati aggiunti.", "Reading data added.", "Datos añadidos."],
  credentials: [
    "Verifica nome utente e password.",
    "Check your username and password.",
    "Comprueba tu nombre de usuario y contraseña.",
  ],
  invalid: [
    "Verifica i dati inseriti.",
    "Check your entries.",
    "Comprueba los datos introducidos.",
  ],
  rate_limited: [
    "Troppi tentativi. Attendi prima di riprovare.",
    "Too many attempts. Wait before trying again.",
    "Demasiados intentos. Espera antes de volver a intentarlo.",
  ],
  unavailable: [
    "Accesso non disponibile. Riprova più tardi.",
    "Sign-in unavailable. Please try again later.",
    "El acceso no está disponible. Vuelve a intentarlo más tarde.",
  ],
  taken: [
    "Nome utente non disponibile.",
    "This username is unavailable.",
    "Nombre de usuario no disponible.",
  ],
  expired: [
    "Richiesta scaduta. Riprova.",
    "Request expired. Please try again.",
    "Solicitud caducada. Vuelve a intentarlo.",
  ],
  linked: [
    "Identità già collegata a un altro account.",
    "This identity is already linked to another account.",
    "Esta identidad ya está vinculada a otra cuenta.",
  ],
  denied: [
    "Accesso con Authentik non riuscito.",
    "Could not sign in with Authentik.",
    "No se ha podido acceder con Authentik.",
  ],
};
export type AuthLabel = keyof typeof words;
export const authText = (lang: Language) => (k: AuthLabel) =>
  words[k][{ it: 0, en: 1, es: 2 }[lang]];
export function authFailure(error: unknown): AuthLabel {
  const message = error instanceof Error ? error.message : "";
  switch (message) {
    case "invalid":
    case "credentials":
    case "rate_limited":
    case "taken":
    case "expired":
    case "linked":
    case "denied":
      return message;
    default:
      return "unavailable";
  }
}
