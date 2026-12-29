use solar_node::NodeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Speaker {
    pub node: NodeId,
    pub zone: String,
    pub private: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Music,
    Response,
    Alarm,
}

#[must_use]
pub fn choose_output<'a>(
    speakers: &'a [Speaker],
    input: NodeId,
    person_zone: Option<&str>,
    personal_content: bool,
) -> Option<&'a Speaker> {
    if personal_content {
        if let Some(private) = speakers.iter().find(|s| s.private) {
            return Some(private);
        }
    }
    if let Some(zone) = person_zone {
        if let Some(found) = speakers.iter().find(|s| !s.private && s.zone == zone) {
            return Some(found);
        }
    }
    speakers
        .iter()
        .find(|s| s.node == input)
        .or_else(|| speakers.iter().find(|s| !s.private))
}

#[must_use]
pub fn duck_levels(active: &[Priority]) -> Vec<(Priority, u8)> {
    let top = active.iter().max().copied();
    active
        .iter()
        .map(|p| {
            let level = match top {
                Some(t) if *p == t => 100,
                Some(Priority::Alarm) => 0,
                Some(_) => 30,
                None => 100,
            };
            (*p, level)
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
pub struct DoNotDisturb {
    pub from_hour: u8,
    pub to_hour: u8,
}

impl DoNotDisturb {
    #[must_use]
    pub const fn allows(&self, hour: u8, priority: Priority) -> bool {
        if matches!(priority, Priority::Alarm) {
            return true;
        }
        let quiet = if self.from_hour <= self.to_hour {
            hour >= self.from_hour && hour < self.to_hour
        } else {
            hour >= self.from_hour || hour < self.to_hour
        };
        !quiet
    }
}
