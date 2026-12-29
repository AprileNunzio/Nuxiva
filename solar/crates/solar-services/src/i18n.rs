#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    It,
    En,
    Fr,
    Es,
}

const TABLE: [(&str, [&str; 4]); 15] = [
    (
        "solar.web.title",
        [
            "Nuxiva Solar",
            "Nuxiva Solar",
            "Nuxiva Solar",
            "Nuxiva Solar",
        ],
    ),
    (
        "solar.web.login",
        ["Accedi", "Sign in", "Connexion", "Acceder"],
    ),
    (
        "solar.web.user",
        ["Utente", "User", "Utilisateur", "Usuario"],
    ),
    (
        "solar.web.password",
        ["Password", "Password", "Mot de passe", "Contraseña"],
    ),
    ("solar.web.submit", ["Entra", "Enter", "Entrer", "Entrar"]),
    (
        "solar.web.logout",
        ["Esci", "Sign out", "Déconnexion", "Salir"],
    ),
    (
        "solar.web.welcome",
        [
            "Benvenuto in Nuxiva Solar",
            "Welcome to Nuxiva Solar",
            "Bienvenue dans Nuxiva Solar",
            "Bienvenido a Nuxiva Solar",
        ],
    ),
    (
        "solar.web.session",
        [
            "Sessione protetta e indipendente dagli altri servizi Nuxiva.",
            "Protected session, independent from the other Nuxiva services.",
            "Session protégée et indépendante des autres services Nuxiva.",
            "Sesión protegida e independiente de los demas servicios Nuxiva.",
        ],
    ),
    (
        "solar.web.error.credentials",
        [
            "Credenziali non valide.",
            "Invalid credentials.",
            "Identifiants invalides.",
            "Credenciales no válidas.",
        ],
    ),
    (
        "solar.web.error.rate",
        [
            "Troppi tentativi, riprova più tardi.",
            "Too many attempts, try again later.",
            "Trop de tentatives, réessayez plus tard.",
            "Demasiados intentos, vuelva a intentarlo mas tarde.",
        ],
    ),
    (
        "solar.web.error.locked",
        [
            "Account bloccato temporaneamente per troppi tentativi.",
            "Account temporarily locked after too many attempts.",
            "Compte temporairement verrouillé après trop de tentatives.",
            "Cuenta bloqueada temporalmente por demasiados intentos.",
        ],
    ),
    (
        "solar.web.error.request",
        [
            "Richiesta non valida.",
            "Invalid request.",
            "Requête invalide.",
            "Solicitud no válida.",
        ],
    ),
    (
        "solar.web.error.setup",
        [
            "Nessun account configurato su questo servizio.",
            "No account is configured on this service.",
            "Aucun compte n'est configuré sur ce service.",
            "No hay ninguna cuenta configurada en este servicio.",
        ],
    ),
    ("solar.web.language", ["it", "en", "fr", "es"]),
    ("solar.web.direction", ["ltr", "ltr", "ltr", "ltr"]),
];

impl Locale {
    #[must_use]
    pub fn pick(header: Option<&str>) -> Self {
        let header = header.unwrap_or_default();
        for part in header.split(',') {
            let tag = part
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            match tag.split('-').next().unwrap_or_default() {
                "it" => return Self::It,
                "en" => return Self::En,
                "fr" => return Self::Fr,
                "es" => return Self::Es,
                _ => {}
            }
        }
        Self::En
    }

    const fn index(self) -> usize {
        match self {
            Self::It => 0,
            Self::En => 1,
            Self::Fr => 2,
            Self::Es => 3,
        }
    }
}

#[must_use]
pub fn text(locale: Locale, key: &str) -> &'static str {
    TABLE
        .iter()
        .find(|(name, _)| *name == key)
        .and_then(|(_, values)| values.get(locale.index()).copied())
        .unwrap_or("")
}

#[must_use]
pub fn keys() -> Vec<&'static str> {
    TABLE.iter().map(|(name, _)| *name).collect()
}

#[must_use]
pub const fn locales() -> [Locale; 4] {
    [Locale::It, Locale::En, Locale::Fr, Locale::Es]
}
