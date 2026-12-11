use site_forge::escape::html;
use site_forge::{Site, build, css};

use crate::error::{WebError, WebResult};
use crate::spec::{Project, Stack};
use crate::templates;

pub const MAX_PROJECT_BYTES: usize = 16 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub body: String,
    pub executable: bool,
}

fn fill(template: &str, project: &Project) -> String {
    template
        .replace("{{NAME}}", &project.name)
        .replace("{{LANG}}", &project.site.lang)
        .replace("{{TITLE_HTML}}", &html(&project.site.title))
        .replace("{{DESCRIPTION_HTML}}", &html(&project.site.description))
}

fn commands(stack: Stack) -> &'static str {
    match stack {
        Stack::ReactTs => {
            "npm install\nnpm run dev\nnpm run build\ndocker build -t app . && docker run --rm -p 8080:8080 app"
        }
        Stack::Php => {
            "php -S 127.0.0.1:8080 public/index.php\nsh tests/smoke.sh\ndocker build -t app . && docker run --rm -p 8080:8080 app"
        }
        Stack::Python => {
            "python3 -m venv .venv && . .venv/bin/activate\npip install -r requirements-dev.txt\npytest -q\nuvicorn app.main:app --port 8080\ndocker build -t app . && docker run --rm -p 8080:8080 app"
        }
        Stack::Rust => {
            "cargo test\ncargo run --release\ndocker build -t app . && docker run --rm -p 8080:8080 app"
        }
        Stack::Java => {
            "mvn -B test\nmvn -B package && java -jar target/*-1.0.0.jar\ndocker build -t app . && docker run --rm -p 8080:8080 app"
        }
    }
}

fn readme(project: &Project) -> String {
    let api = if project.stack == Stack::ReactTs {
        ""
    } else {
        "\n## API\n\n- `GET /api/health` restituisce lo stato del servizio.\n- `POST /api/contact` accetta JSON `{name, email, message}` validato, con limite di 16 KB e 5 richieste al minuto per indirizzo.\n"
    };
    format!(
        "# {}\n\n{}\n\nStack: {}\n\n## Comandi\n\n```sh\n{}\n```\n{api}\n## Sicurezza\n\n- Content-Security-Policy rigida, HSTS, nosniff, Referrer-Policy e Permissions-Policy su ogni risposta.\n- Nessun segreto nel codice; il container gira come utente senza privilegi.\n- Testi escapati e link validati prima della generazione.\n",
        project.site.title.replace(['\n', '#'], " "),
        project.site.description.replace('\n', " "),
        project.stack.label(),
        commands(project.stack)
    )
}

fn react_extras(site: &Site) -> WebResult<Vec<File>> {
    let content = serde_json::to_string_pretty(site).map_err(|_| WebError::Malformed)?;
    Ok(vec![
        File {
            path: "src/content.json".to_owned(),
            body: content,
            executable: false,
        },
        File {
            path: "src/style.css".to_owned(),
            body: css(&site.theme)?,
            executable: false,
        },
        File {
            path: "public/robots.txt".to_owned(),
            body: "User-agent: *\nAllow: /\n".to_owned(),
            executable: false,
        },
    ])
}

pub fn generate(project: &Project) -> WebResult<Vec<File>> {
    let mut files: Vec<File> = templates::of(project.stack)
        .iter()
        .map(|(path, body)| File {
            path: (*path).to_owned(),
            body: fill(body, project),
            executable: std::path::Path::new(path)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("sh")),
        })
        .collect();
    match project.stack.site_dir() {
        Some(dir) => {
            for (name, body) in build(&project.site)? {
                files.push(File {
                    path: format!("{dir}/{name}"),
                    body,
                    executable: false,
                });
            }
        }
        None => files.extend(react_extras(&project.site)?),
    }
    files.push(File {
        path: "README.md".to_owned(),
        body: readme(project),
        executable: false,
    });
    let total = files
        .iter()
        .fold(0usize, |sum, f| sum.saturating_add(f.body.len()));
    if total > MAX_PROJECT_BYTES {
        return Err(WebError::Budget);
    }
    Ok(files)
}
