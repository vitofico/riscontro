// Selection uses canonical topics. Translate only the labels sent to readers.
pub(super) fn localized<'a>(key: &'a str, lang: &str) -> &'a str {
    let labels = match key {
        "Elections" => ["Elezioni", "Elecciones", "Élections", "Wahlen"],
        "Public finances" => [
            "Finanza pubblica",
            "Finanzas públicas",
            "Finances publiques",
            "Öffentliche Finanzen",
        ],
        "Housing" => ["Casa", "Vivienda", "Logement", "Wohnen"],
        "Healthcare" => ["Sanità", "Sanidad", "Santé", "Gesundheit"],
        "Labour" => ["Lavoro", "Trabajo", "Travail", "Arbeit"],
        "Education" => ["Istruzione", "Educación", "Éducation", "Bildung"],
        "Energy" => ["Energia", "Energía", "Énergie", "Energie"],
        "Trade" => ["Commercio", "Comercio", "Commerce", "Handel"],
        "Reported death tolls" => [
            "Bilanci delle vittime",
            "Cifras de fallecidos",
            "Bilans humains",
            "Gemeldete Opferzahlen",
        ],
        "Economic restrictions" => [
            "Restrizioni economiche",
            "Restricciones económicas",
            "Restrictions économiques",
            "Wirtschaftsbeschränkungen",
        ],
        "Ceasefires" => [
            "Cessate il fuoco",
            "Altos el fuego",
            "Cessez-le-feu",
            "Waffenruhen",
        ],
        "Monetary policy" => [
            "Politica monetaria",
            "Política monetaria",
            "Politique monétaire",
            "Geldpolitik",
        ],
        "Extreme weather" => ["Maltempo", "Tiempo extremo", "Intempéries", "Unwetter"],
        "Rail travel" => [
            "Ferrovie",
            "Ferrocarril",
            "Trafic ferroviaire",
            "Bahnverkehr",
        ],
        "Aviation" => ["Aviazione", "Aviación", "Aviation", "Luftfahrt"],
        "Migration" => ["Migrazioni", "Migración", "Migrations", "Migration"],
        "Diplomacy" => ["Diplomazia", "Diplomacia", "Diplomatie", "Diplomatie"],
        "Military action" => [
            "Operazioni militari",
            "Operaciones militares",
            "Opérations militaires",
            "Militäreinsätze",
        ],
        "Cybersecurity" => [
            "Sicurezza informatica",
            "Ciberseguridad",
            "Cybersécurité",
            "Cybersicherheit",
        ],
        "Environment" => ["Ambiente", "Medio ambiente", "Environnement", "Umwelt"],
        "Natural hazards" => [
            "Rischi naturali",
            "Riesgos naturales",
            "Risques naturels",
            "Naturgefahren",
        ],
        "Road safety" => [
            "Sicurezza stradale",
            "Seguridad vial",
            "Sécurité routière",
            "Verkehrssicherheit",
        ],
        "Humanitarian aid" => [
            "Aiuti umanitari",
            "Ayuda humanitaria",
            "Aide humanitaire",
            "Humanitäre Hilfe",
        ],
        "Sanctions" => ["Sanzioni", "Sanciones", "Sanctions", "Sanktionen"],
        "Prisoner exchanges" => [
            "Scambi di prigionieri",
            "Intercambios de prisioneros",
            "Échanges de prisonniers",
            "Gefangenenaustausch",
        ],
        "Financial transfers" => [
            "Trasferimenti di denaro",
            "Transferencias de dinero",
            "Transferts d’argent",
            "Geldtransfers",
        ],
        _ => return key,
    };
    match lang {
        "it" => labels[0],
        "es" => labels[1],
        "fr" => labels[2],
        "de" => labels[3],
        _ => key,
    }
}
