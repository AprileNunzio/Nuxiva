use std::fmt::Write as _;

use crate::error::ForgeResult;
use crate::escape::{self, html};
use crate::spec::{Action, Block, Item, Page, Site};

pub const CSP: &str = "default-src 'none'; style-src 'self'; img-src 'self' https:; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

fn heading(out: &mut String, text: &str) {
    if !text.is_empty() {
        let _ = write!(out, "<h2>{}</h2>", html(text));
    }
}

fn paragraphs(out: &mut String, text: &str) {
    for part in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        let _ = write!(out, "<p>{}</p>", html(part).replace('\n', "<br>"));
    }
}

fn action(out: &mut String, value: Option<&Action>, slugs: &[String]) -> ForgeResult<()> {
    if let Some(a) = value {
        let href = escape::link(&a.href, slugs)?;
        let external = href.starts_with("https://");
        let rel = if external {
            " rel=\"noopener noreferrer external\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "<a class=\"button\" href=\"{}\"{rel}>{}</a>",
            html(&href),
            html(&a.label)
        );
    }
    Ok(())
}

fn cards(out: &mut String, items: &[Item]) {
    out.push_str("<div class=\"grid\">");
    for item in items {
        let _ = write!(
            out,
            "<article class=\"card\"><h3>{}</h3>",
            html(&item.title)
        );
        paragraphs(out, &item.text);
        out.push_str("</article>");
    }
    out.push_str("</div>");
}

fn dial(phone: &str) -> String {
    phone
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect()
}

pub fn block(out: &mut String, index: usize, b: &Block, slugs: &[String]) -> ForgeResult<()> {
    let class = match b {
        Block::Hero { .. } => "hero",
        Block::Text { .. } => "text",
        Block::Features { .. } => "features",
        Block::Gallery { .. } => "gallery",
        Block::Faq { .. } => "faq",
        Block::Pricing { .. } => "pricing",
        Block::Quote { .. } => "quote",
        Block::Contact { .. } => "contact",
    };
    let _ = write!(out, "<section id=\"s{index}\" class=\"{class}\">");
    match b {
        Block::Hero {
            heading: h,
            text,
            action: a,
        } => {
            let _ = write!(out, "<h1>{}</h1>", html(h));
            paragraphs(out, text);
            action(out, a.as_ref(), slugs)?;
        }
        Block::Text {
            heading: h,
            paragraphs: list,
        } => {
            heading(out, h);
            for p in list {
                paragraphs(out, p);
            }
        }
        Block::Features { heading: h, items } => {
            heading(out, h);
            cards(out, items);
        }
        Block::Gallery { heading: h, images } => {
            heading(out, h);
            out.push_str("<div class=\"grid\">");
            for picture in images {
                let src = escape::image(&picture.src)?;
                let _ = write!(
                    out,
                    "<figure><img src=\"{}\" alt=\"{}\" loading=\"lazy\" decoding=\"async\" referrerpolicy=\"no-referrer\"><figcaption>{}</figcaption></figure>",
                    html(&src),
                    html(&picture.alt),
                    html(&picture.alt)
                );
            }
            out.push_str("</div>");
        }
        Block::Faq { heading: h, items } => {
            heading(out, h);
            for item in items {
                let _ = write!(out, "<details><summary>{}</summary>", html(&item.title));
                paragraphs(out, &item.text);
                out.push_str("</details>");
            }
        }
        Block::Pricing { heading: h, plans } => {
            heading(out, h);
            out.push_str("<div class=\"grid\">");
            for plan in plans {
                let _ = write!(
                    out,
                    "<article class=\"card plan\"><h3>{}</h3><p class=\"price\">{}</p><ul>",
                    html(&plan.name),
                    html(&plan.price)
                );
                for feature in &plan.features {
                    let _ = write!(out, "<li>{}</li>", html(feature));
                }
                out.push_str("</ul>");
                action(out, plan.action.as_ref(), slugs)?;
                out.push_str("</article>");
            }
            out.push_str("</div>");
        }
        Block::Quote { text, author } => {
            out.push_str("<blockquote>");
            paragraphs(out, text);
            if !author.is_empty() {
                let _ = write!(out, "<cite>{}</cite>", html(author));
            }
            out.push_str("</blockquote>");
        }
        Block::Contact {
            heading: h,
            email,
            phone,
            address,
        } => {
            heading(out, h);
            out.push_str("<address>");
            if !email.is_empty() {
                let _ = write!(out, "<p><a href=\"mailto:{0}\">{0}</a></p>", html(email));
            }
            if !phone.is_empty() {
                let _ = write!(
                    out,
                    "<p><a href=\"tel:{}\">{}</a></p>",
                    html(&dial(phone)),
                    html(phone)
                );
            }
            if !address.is_empty() {
                let _ = write!(out, "<p>{}</p>", html(address));
            }
            out.push_str("</address>");
        }
    }
    out.push_str("</section>");
    Ok(())
}

fn nav(out: &mut String, site: &Site, current: &str) {
    out.push_str("<nav aria-label=\"principale\"><ul>");
    for page in site.pages.iter().filter(|p| p.nav) {
        let here = if page.slug == current {
            " aria-current=\"page\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "<li><a href=\"{}.html\"{here}>{}</a></li>",
            page.slug,
            html(&page.title)
        );
    }
    out.push_str("</ul></nav>");
}

pub fn page(site: &Site, page: &Page) -> ForgeResult<String> {
    let slugs = site.slugs();
    let mut out = String::with_capacity(8192);
    let title = if page.slug == "index" {
        html(&site.title)
    } else {
        format!("{} · {}", html(&page.title), html(&site.title))
    };
    let _ = write!(
        out,
        "<!DOCTYPE html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"{CSP}\"><meta name=\"referrer\" content=\"no-referrer\"><title>{title}</title>",
        html(&site.lang)
    );
    if !site.description.is_empty() {
        let _ = write!(
            out,
            "<meta name=\"description\" content=\"{}\">",
            html(&site.description)
        );
    }
    if !site.base_url.is_empty() {
        let base = site.base_url.trim_end_matches('/');
        let _ = write!(
            out,
            "<link rel=\"canonical\" href=\"{}/{}.html\">",
            html(base),
            page.slug
        );
    }
    let _ = write!(
        out,
        "<link rel=\"stylesheet\" href=\"style.css\"></head><body><a class=\"skip\" href=\"#contenuto\">Vai al contenuto</a><header><a class=\"brand\" href=\"index.html\">{}</a>",
        html(&site.title)
    );
    nav(&mut out, site, &page.slug);
    out.push_str("</header><main id=\"contenuto\">");
    for (index, b) in page.blocks.iter().enumerate() {
        block(&mut out, index, b, &slugs)?;
    }
    out.push_str("</main><footer>");
    let footer = if site.footer.is_empty() {
        &site.title
    } else {
        &site.footer
    };
    let _ = writeln!(out, "<p>{}</p></footer></body></html>", html(footer));
    Ok(out)
}

#[must_use]
pub fn sitemap(site: &Site) -> Option<String> {
    if site.base_url.is_empty() {
        return None;
    }
    let base = escape::xml(site.base_url.trim_end_matches('/'));
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for page in &site.pages {
        let _ = writeln!(out, "<url><loc>{base}/{}.html</loc></url>", page.slug);
    }
    out.push_str("</urlset>\n");
    Some(out)
}

#[must_use]
pub fn robots(site: &Site) -> String {
    if site.base_url.is_empty() {
        return "User-agent: *\nAllow: /\n".to_owned();
    }
    format!(
        "User-agent: *\nAllow: /\nSitemap: {}/sitemap.xml\n",
        site.base_url.trim_end_matches('/')
    )
}
