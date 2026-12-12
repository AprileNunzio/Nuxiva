use nuxiva_cam_proto::{CamError, CamResult};

use crate::family::{Candidate, Family};

const SOURCES: [&str; 12] = [
    include_str!("../data/hikvision.json"),
    include_str!("../data/dahua.json"),
    include_str!("../data/reolink.json"),
    include_str!("../data/tapo.json"),
    include_str!("../data/foscam.json"),
    include_str!("../data/axis.json"),
    include_str!("../data/ezviz.json"),
    include_str!("../data/uniview.json"),
    include_str!("../data/hanwha.json"),
    include_str!("../data/vivotek.json"),
    include_str!("../data/wyze.json"),
    include_str!("../data/generic.json"),
];

#[derive(Debug, Clone)]
pub struct Catalog {
    families: Vec<Family>,
}

impl Catalog {
    pub fn load() -> CamResult<Self> {
        let mut families = Vec::new();
        for source in SOURCES {
            families
                .push(serde_json::from_str::<Family>(source).map_err(|_| CamError::BadResponse)?);
        }
        Ok(Self { families })
    }

    #[must_use]
    pub fn families(&self) -> &[Family] {
        &self.families
    }

    #[must_use]
    pub fn rank(&self, hints: &[&str]) -> Vec<&Family> {
        let mut ordered: Vec<&Family> = Vec::new();
        for hint in hints {
            for family in &self.families {
                if family.id != "generic"
                    && family.matches(hint)
                    && !ordered.iter().any(|f| f.id == family.id)
                {
                    ordered.push(family);
                }
            }
        }
        for family in &self.families {
            if !ordered.iter().any(|f| f.id == family.id) {
                ordered.push(family);
            }
        }
        ordered
    }

    #[must_use]
    pub fn candidates(
        &self,
        hints: &[&str],
        channel: u8,
        rtsp_ports: &[u16],
        limit: usize,
    ) -> Vec<Candidate> {
        let mut out: Vec<Candidate> = Vec::new();
        for family in self.rank(hints) {
            for template in family.candidates(channel) {
                for port in rtsp_ports {
                    let known = out
                        .iter()
                        .any(|c| c.path == template.path && c.port == *port);
                    if !known {
                        out.push(Candidate {
                            port: *port,
                            ..template.clone()
                        });
                    }
                }
            }
        }
        out.truncate(limit);
        out
    }
}
