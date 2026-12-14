#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationPolicy {
    pub canonical_relation: &'static str,
    pub inverse_relation: &'static str,
    pub role: &'static str,
    pub authorization: &'static str,
    pub membership: &'static str,
}

fn auth_rank(auth: &str) -> u8 {
    match auth.trim().to_ascii_lowercase().as_str() {
        "critical" => 5,
        "files" => 4,
        "personal" => 3,
        "home" => 2,
        "info" => 1,
        _ => 0,
    }
}

fn role_effective_auth(role: &str, explicit_auth: &str) -> u8 {
    let explicit = auth_rank(explicit_auth);
    if explicit > 0 {
        return explicit;
    }
    match role.trim().to_ascii_lowercase().as_str() {
        "owner" => 5,
        "family" => 3,
        "staff" => 2,
        _ => 1,
    }
}

fn rank_to_auth(rank: u8) -> &'static str {
    match rank {
        5 => "critical",
        4 => "files",
        3 => "personal",
        2 => "home",
        _ => "info",
    }
}

#[must_use]
pub fn resolve_relation_policy(
    raw_relation: &str,
    presenter_role: &str,
    presenter_auth: &str,
) -> RelationPolicy {
    let key = raw_relation.trim().to_ascii_lowercase();
    let (canonical, inverse, role, desired_rank, membership) = match key.as_str() {
        "coniuge" | "moglie" | "marito" | "spouse" | "wife" | "husband" => {
            ("coniuge", "coniuge", "family", 3_u8, "home")
        }
        "partner" | "compagno" | "compagna" => ("partner", "partner", "family", 3_u8, "home"),
        "fidanzato" | "fidanzata" | "fiance" | "girlfriend" | "boyfriend" => {
            ("fidanzato", "fidanzato", "family", 2_u8, "home")
        }
        "sorella" | "fratello" | "sister" | "brother" | "hermana" | "hermano" | "soeur"
        | "frere" => ("fratello", "fratello", "family", 2_u8, "home"),
        "madre" | "mamma" | "mother" | "mom" => ("madre", "figlio", "family", 3_u8, "home"),
        "padre" | "papa" | "papà" | "father" | "dad" => {
            ("padre", "figlio", "family", 3_u8, "home")
        }
        "figlio" | "figlia" | "son" | "daughter" => ("figlio", "genitore", "family", 2_u8, "home"),
        "genitore" | "parent" => ("genitore", "figlio", "family", 3_u8, "home"),
        "nonno" | "nonna" | "grandfather" | "grandmother" => {
            ("nonno", "nipote_nonno", "family", 2_u8, "home")
        }
        "nipote" | "grandchild" => ("nipote_nonno", "nonno", "family", 2_u8, "home"),
        "zio" | "zia" | "uncle" | "aunt" => ("zio", "nipote_zio", "family", 2_u8, "home"),
        "cugino" | "cugina" | "cousin" => ("cugino", "cugino", "family", 2_u8, "home"),
        "suocero" | "suocera" => ("suocero", "genero_nuora", "family", 2_u8, "home"),
        "cognato" | "cognata" => ("cognato", "cognato", "family", 2_u8, "home"),
        "amico" | "amica" | "friend" | "amigo" | "amiga" | "ami" | "amie" => {
            ("amico", "amico", "friend", 1_u8, "")
        }
        "collega" | "colleague" | "coworker" => ("collega", "collega", "friend", 1_u8, "business"),
        "collaboratore" | "collaboratrice" | "staff" => {
            ("collaboratore", "responsabile", "staff", 1_u8, "business")
        }
        "vicino" | "vicina" | "neighbor" => ("vicino", "vicino", "guest", 1_u8, ""),
        "medico" | "dottore" | "dottoressa" | "doctor" => {
            ("medico", "paziente", "service", 1_u8, "")
        }
        _ => ("altro", "altro", "guest", 1_u8, ""),
    };

    let presenter_cap = role_effective_auth(presenter_role, presenter_auth);
    let granted_rank = desired_rank.min(presenter_cap).max(1);
    RelationPolicy {
        canonical_relation: canonical,
        inverse_relation: inverse,
        role,
        authorization: rank_to_auth(granted_rank),
        membership,
    }
}
