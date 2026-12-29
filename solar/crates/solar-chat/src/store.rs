use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use solar_domain::{
    Clock, ConversationId, Entropy, ErrorKind, Label, Message, MessageId, MessageText, ProjectId,
    Role, SolarError, SolarResult,
};
use solar_vault::Vault;

use crate::frame::{ZERO_HASH, aad, append_frame, exists, read_frames};

pub const MAX_MESSAGES: usize = 100_000;
const EXTENSION: &str = "nxc";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    title: Label,
    created_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationSummary {
    pub id: ConversationId,
    pub title: Label,
    pub created_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamagedConversation {
    pub id: ConversationId,
    pub reason: &'static str,
}

#[derive(Debug, Default)]
pub struct ConversationListing {
    pub readable: Vec<ConversationSummary>,
    pub damaged: Vec<DamagedConversation>,
}

#[derive(Debug)]
pub struct ConversationStore {
    dir: PathBuf,
    project: ProjectId,
    vault: Arc<Vault>,
    clock: Arc<dyn Clock>,
    entropy: Arc<dyn Entropy>,
}

impl ConversationStore {
    #[must_use]
    pub fn new(
        dir: PathBuf,
        project: ProjectId,
        vault: Arc<Vault>,
        clock: Arc<dyn Clock>,
        entropy: Arc<dyn Entropy>,
    ) -> Self {
        Self {
            dir,
            project,
            vault,
            clock,
            entropy,
        }
    }

    fn path(&self, id: ConversationId) -> PathBuf {
        self.dir.join(format!("{id}.{EXTENSION}"))
    }

    fn seal<T: Serialize>(
        &self,
        id: ConversationId,
        seq: u64,
        prev: &[u8; 32],
        value: &T,
    ) -> SolarResult<Vec<u8>> {
        let plain = serde_json::to_vec(value).map_err(|e| {
            SolarError::invalid("solar.error.chat.encode").with_detail(e.to_string())
        })?;
        self.vault.seal(&aad(self.project, id, seq, prev), &plain)
    }

    pub fn create(&mut self, title: &str) -> SolarResult<ConversationSummary> {
        let header = Header {
            title: Label::parse(title)?,
            created_ms: self.clock.now_ms(),
        };
        let id = ConversationId::generate(self.entropy.as_ref())?;
        let blob = self.seal(id, 0, &ZERO_HASH, &header)?;
        append_frame(&self.path(id), &blob, true)?;
        Ok(ConversationSummary {
            id,
            title: header.title,
            created_ms: header.created_ms,
        })
    }

    pub fn append(&mut self, id: ConversationId, role: Role, text: &str) -> SolarResult<Message> {
        let path = self.path(id);
        if !exists(&path) {
            return Err(SolarError::not_found("solar.error.chat.not_found"));
        }
        let frames = read_frames(&path)?;
        if frames.len() > MAX_MESSAGES {
            return Err(SolarError::limit("solar.error.chat.too_many"));
        }
        let seq = u64::try_from(frames.len())
            .map_err(|_| SolarError::limit("solar.error.chat.too_many"))?;
        let prev = frames
            .last()
            .map_or(ZERO_HASH, |blob| *blake3::hash(blob).as_bytes());
        let message = Message {
            id: MessageId::generate(self.entropy.as_ref())?,
            role,
            text: MessageText::parse(text)?,
            at_ms: self.clock.now_ms(),
        };
        let blob = self.seal(id, seq, &prev, &message)?;
        append_frame(&path, &blob, false)?;
        Ok(message)
    }

    fn open_frames(&self, id: ConversationId) -> SolarResult<(Header, Vec<Message>)> {
        let path = self.path(id);
        if !exists(&path) {
            return Err(SolarError::not_found("solar.error.chat.not_found"));
        }
        let frames = read_frames(&path)?;
        let mut prev = ZERO_HASH;
        let mut header = None;
        let mut messages = Vec::new();
        for (index, blob) in frames.iter().enumerate() {
            let seq =
                u64::try_from(index).map_err(|_| SolarError::limit("solar.error.chat.too_many"))?;
            let plain = self.vault.open(&aad(self.project, id, seq, &prev), blob)?;
            if index == 0 {
                header = Some(serde_json::from_slice::<Header>(&plain).map_err(|e| {
                    SolarError::integrity("solar.error.chat.decode").with_detail(e.to_string())
                })?);
            } else {
                messages.push(serde_json::from_slice::<Message>(&plain).map_err(|e| {
                    SolarError::integrity("solar.error.chat.decode").with_detail(e.to_string())
                })?);
            }
            prev = *blake3::hash(blob).as_bytes();
        }
        let header = header.ok_or(SolarError::integrity("solar.error.chat.no_header"))?;
        Ok((header, messages))
    }

    pub fn load(&self, id: ConversationId) -> SolarResult<Vec<Message>> {
        self.open_frames(id).map(|(_, messages)| messages)
    }

    pub fn list(&self) -> SolarResult<Vec<ConversationSummary>> {
        let listing = self.list_with_damage()?;
        match listing.damaged.first() {
            Some(damaged) => Err(SolarError::integrity(damaged.reason)),
            None => Ok(listing.readable),
        }
    }

    pub fn list_with_damage(&self) -> SolarResult<ConversationListing> {
        let reader =
            fs::read_dir(&self.dir).map_err(|e| SolarError::io("solar.error.chat.list", &e))?;
        let mut listing = ConversationListing::default();
        for item in reader {
            let item = item.map_err(|e| SolarError::io("solar.error.chat.list", &e))?;
            let name = item.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(&format!(".{EXTENSION}")) else {
                continue;
            };
            let id = ConversationId::parse(stem)?;
            match self.open_frames(id) {
                Ok((header, _)) => listing.readable.push(ConversationSummary {
                    id,
                    title: header.title,
                    created_ms: header.created_ms,
                }),
                Err(error) if error.kind() == ErrorKind::Integrity => {
                    listing.damaged.push(DamagedConversation {
                        id,
                        reason: error.key(),
                    });
                }
                Err(error) => return Err(error),
            }
        }
        listing.readable.sort_by_key(|c| c.created_ms);
        Ok(listing)
    }
}
