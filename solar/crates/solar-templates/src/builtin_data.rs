use crate::Builtin;

pub const ALL: [Builtin; 2] = [
    Builtin {
        manifest: r#"
schema_version = 1
id = "database"
name_key = "solar.profile.database"
languages = ["sql", "python"]
[toolchain]
requires = [{ id = "python", version = "3.12" }]
[commands]
build = { capability = "RunScript", file = "scripts/migrate.py" }
test = { capability = "RunScript", file = "scripts/check.py" }
[artifacts]
outputs = ["db/*.sql", "db/*.db"]
[checks]
required = ["migrations", "integrity", "backup"]
"#,
        files: &[
            ("README.md", "# {{name}}\n"),
            (
                "db/schema.sql",
                "create table if not exists items (id integer primary key, name text not null);\n",
            ),
            (
                "scripts/migrate.py",
                "import sqlite3, pathlib\nroot = pathlib.Path(__file__).resolve().parent.parent\nconn = sqlite3.connect(root / 'db' / '{{slug}}.db')\nconn.executescript((root / 'db' / 'schema.sql').read_text(encoding='utf-8'))\nconn.commit()\nconn.close()\n",
            ),
            (
                "scripts/check.py",
                "import sqlite3, pathlib\nroot = pathlib.Path(__file__).resolve().parent.parent\nconn = sqlite3.connect(root / 'db' / '{{slug}}.db')\nassert conn.execute('pragma integrity_check').fetchone()[0] == 'ok'\n",
            ),
        ],
    },
    Builtin {
        manifest: r#"
schema_version = 1
id = "script"
name_key = "solar.profile.script"
languages = ["python", "powershell"]
[toolchain]
requires = [{ id = "python", version = "3.12" }]
[commands]
run = { capability = "RunScript", file = "main.py" }
test = { capability = "RunScript", file = "test_main.py" }
[checks]
required = ["unit-tests"]
"#,
        files: &[
            ("README.md", "# {{name}}\n"),
            (
                "main.py",
                "def main() -> None:\n    print('{{name}}')\n\n\nif __name__ == '__main__':\n    main()\n",
            ),
            ("test_main.py", "import main\n\nmain.main()\n"),
        ],
    },
];
