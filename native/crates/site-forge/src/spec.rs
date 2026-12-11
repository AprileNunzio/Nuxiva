use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::{ForgeError, ForgeResult};
use crate::escape;

pub const MAX_PAGES: usize = 32;
pub const MAX_BLOCKS: usize = 40;
pub const MAX_ITEMS: usize = 24;
const MAX_TEXT: usize = 4000;
const MAX_LINE: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    #[serde(default = "accent")]
    pub accent: String,
    #[serde(default)]
    pub mode: Mode,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            accent: accent(),
            mode: Mode::Light,
        }
    }
}

fn accent() -> String {
    "#2563eb".to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub label: String,
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    pub src: String,
    pub alt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub name: String,
    pub price: String,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub action: Option<Action>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Block {
    Hero {
        heading: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        action: Option<Action>,
    },
    Text {
        #[serde(default)]
        heading: String,
        paragraphs: Vec<String>,
    },
    Features {
        #[serde(default)]
        heading: String,
        items: Vec<Item>,
    },
    Gallery {
        #[serde(default)]
        heading: String,
        images: Vec<Picture>,
    },
    Faq {
        #[serde(default)]
        heading: String,
        items: Vec<Item>,
    },
    Pricing {
        #[serde(default)]
        heading: String,
        plans: Vec<Plan>,
    },
    Quote {
        text: String,
        #[serde(default)]
        author: String,
    },
    Contact {
        #[serde(default)]
        heading: String,
        #[serde(default)]
        email: String,
        #[serde(default)]
        phone: String,
        #[serde(default)]
        address: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub slug: String,
    pub title: String,
    #[serde(default = "yes")]
    pub nav: bool,
    pub blocks: Vec<Block>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    pub title: String,
    #[serde(default = "lang")]
    pub lang: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub footer: String,
    pub pages: Vec<Page>,
}

fn lang() -> String {
    "it".to_owned()
}

fn line(value: &str, what: &'static str, required: bool) -> ForgeResult<()> {
    if (required && value.trim().is_empty()) || value.chars().count() > MAX_LINE {
        return Err(ForgeError::Invalid(what));
    }
    Ok(())
}

fn text(value: &str, what: &'static str) -> ForgeResult<()> {
    if value.chars().count() > MAX_TEXT {
        return Err(ForgeError::Invalid(what));
    }
    Ok(())
}

fn count<T>(items: &[T], what: &'static str) -> ForgeResult<()> {
    if items.is_empty() || items.len() > MAX_ITEMS {
        return Err(ForgeError::Invalid(what));
    }
    Ok(())
}

impl Site {
    pub fn parse(raw: &str) -> ForgeResult<Self> {
        let site: Self = serde_json::from_str(raw).map_err(|_| ForgeError::Malformed)?;
        site.validate()?;
        Ok(site)
    }

    #[must_use]
    pub fn slugs(&self) -> Vec<String> {
        self.pages.iter().map(|p| p.slug.clone()).collect()
    }

    pub fn validate(&self) -> ForgeResult<()> {
        line(&self.title, "title", true)?;
        line(&self.footer, "footer", false)?;
        text(&self.description, "description")?;
        let lang_ok =
            (2..=3).contains(&self.lang.len()) && self.lang.bytes().all(|b| b.is_ascii_lowercase());
        if !lang_ok {
            return Err(ForgeError::Invalid("lang"));
        }
        if !self.base_url.is_empty() && !escape::https_host_ok(&self.base_url) {
            return Err(ForgeError::Invalid("base_url"));
        }
        escape::color(&self.theme.accent)?;
        if self.pages.is_empty() || self.pages.len() > MAX_PAGES {
            return Err(ForgeError::Invalid("pages"));
        }
        let mut seen = HashSet::new();
        for page in &self.pages {
            if !escape::slug_ok(&page.slug) || !seen.insert(page.slug.as_str()) {
                return Err(ForgeError::Invalid("slug"));
            }
            line(&page.title, "page_title", true)?;
            if page.blocks.is_empty() || page.blocks.len() > MAX_BLOCKS {
                return Err(ForgeError::Invalid("blocks"));
            }
        }
        if !seen.contains("index") {
            return Err(ForgeError::Invalid("index_missing"));
        }
        let slugs = self.slugs();
        self.pages
            .iter()
            .flat_map(|p| p.blocks.iter())
            .try_for_each(|b| block(b, &slugs))
    }
}

fn action(value: Option<&Action>, slugs: &[String]) -> ForgeResult<()> {
    if let Some(a) = value {
        line(&a.label, "action_label", true)?;
        escape::link(&a.href, slugs)?;
    }
    Ok(())
}

fn items(list: &[Item]) -> ForgeResult<()> {
    count(list, "items")?;
    list.iter().try_for_each(|i| {
        line(&i.title, "item_title", true)?;
        text(&i.text, "item_text")
    })
}

fn block(b: &Block, slugs: &[String]) -> ForgeResult<()> {
    match b {
        Block::Hero {
            heading,
            text: body,
            action: a,
        } => {
            line(heading, "heading", true)?;
            text(body, "text")?;
            action(a.as_ref(), slugs)
        }
        Block::Text {
            heading,
            paragraphs,
        } => {
            line(heading, "heading", false)?;
            count(paragraphs, "paragraphs")?;
            paragraphs.iter().try_for_each(|p| text(p, "paragraph"))
        }
        Block::Features {
            heading,
            items: list,
        }
        | Block::Faq {
            heading,
            items: list,
        } => {
            line(heading, "heading", false)?;
            items(list)
        }
        Block::Gallery { heading, images } => {
            line(heading, "heading", false)?;
            count(images, "images")?;
            images.iter().try_for_each(|i| {
                line(&i.alt, "alt", true)?;
                escape::image(&i.src).map(drop)
            })
        }
        Block::Pricing { heading, plans } => {
            line(heading, "heading", false)?;
            count(plans, "plans")?;
            plans.iter().try_for_each(|p| {
                line(&p.name, "plan_name", true)?;
                line(&p.price, "plan_price", true)?;
                if p.features.len() > MAX_ITEMS {
                    return Err(ForgeError::Invalid("plan_features"));
                }
                p.features
                    .iter()
                    .try_for_each(|f| line(f, "plan_feature", true))?;
                action(p.action.as_ref(), slugs)
            })
        }
        Block::Quote { text: body, author } => {
            line(author, "author", false)?;
            if body.trim().is_empty() {
                return Err(ForgeError::Invalid("quote"));
            }
            text(body, "quote")
        }
        Block::Contact {
            heading,
            email,
            phone,
            address,
        } => {
            line(heading, "heading", false)?;
            line(address, "address", false)?;
            if email.is_empty() && phone.is_empty() && address.is_empty() {
                return Err(ForgeError::Invalid("contact_empty"));
            }
            if !email.is_empty() && !escape::email_ok(email) {
                return Err(ForgeError::Invalid("email"));
            }
            if !phone.is_empty() && !escape::phone_ok(phone) {
                return Err(ForgeError::Invalid("phone"));
            }
            Ok(())
        }
    }
}
