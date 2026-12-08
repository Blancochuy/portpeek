use crate::model::Framework;
use std::io::Read;
use std::path::Path;

const fn fw(id: &'static str, name: &'static str, language: &'static str) -> Framework {
    Framework { id, name, language }
}

const NEXTJS: Framework = fw("nextjs", "Next.js", "JavaScript");
const NUXT: Framework = fw("nuxt", "Nuxt", "JavaScript");
const ASTRO: Framework = fw("astro", "Astro", "JavaScript");
const SVELTEKIT: Framework = fw("sveltekit", "SvelteKit", "JavaScript");
const REMIX: Framework = fw("remix", "Remix", "JavaScript");
const ANGULAR: Framework = fw("angular", "Angular", "JavaScript");
const REACT: Framework = fw("react", "React", "JavaScript");
const VITE: Framework = fw("vite", "Vite", "JavaScript");
const NESTJS: Framework = fw("nestjs", "NestJS", "JavaScript");
const EXPRESS: Framework = fw("express", "Express", "JavaScript");
const NODE: Framework = fw("node", "Node.js", "JavaScript");
const BUN: Framework = fw("bun", "Bun", "JavaScript");
const DENO: Framework = fw("deno", "Deno", "JavaScript");
const LARAVEL: Framework = fw("laravel", "Laravel", "PHP");
const PHP: Framework = fw("php", "PHP", "PHP");
const DJANGO: Framework = fw("django", "Django", "Python");
const FLASK: Framework = fw("flask", "Flask", "Python");
const FASTAPI: Framework = fw("fastapi", "FastAPI", "Python");
const PYTHON: Framework = fw("python", "Python", "Python");
const RAILS: Framework = fw("rails", "Rails", "Ruby");
const RUBY: Framework = fw("ruby", "Ruby", "Ruby");
const RUST: Framework = fw("rust", "Rust", "Rust");
const GO: Framework = fw("go", "Go", "Go");
const DOTNET: Framework = fw("dotnet", ".NET", "C#");
const SPRING: Framework = fw("spring", "Spring Boot", "Java");
const JAVA: Framework = fw("java", "Java", "Java");
const POSTGRES: Framework = fw("postgres", "PostgreSQL", "Database");
const MYSQL: Framework = fw("mysql", "MySQL", "Database");
const REDIS: Framework = fw("redis", "Redis", "Database");
const MONGODB: Framework = fw("mongodb", "MongoDB", "Database");
const DOCKER: Framework = fw("docker", "Docker", "Container");

/// Ids that only say "a runtime is running"; a project file may refine them.
const GENERIC_IDS: &[&str] = &["node", "bun", "python", "php", "ruby"];

/// Process name and argument words, matched as whole words (a pattern with spaces is a word sequence).
/// Order matters: the first match wins, so specific tools sit above the runtimes.
const CMD_RULES: &[(&[&str], Framework)] = &[
    (&["svelte-kit", "@sveltejs kit"], SVELTEKIT),
    (&["next"], NEXTJS),
    (&["nuxt", "nuxi"], NUXT),
    (&["astro"], ASTRO),
    (&["remix", "react-router dev", "@remix-run"], REMIX),
    (&["ng serve", "@angular"], ANGULAR),
    (&["react-scripts"], REACT),
    (&["nest start", "@nestjs"], NESTJS),
    (&["vite"], VITE),
    (&["artisan"], LARAVEL),
    (&["runserver"], DJANGO),
    (&["flask"], FLASK),
    (&["uvicorn", "fastapi"], FASTAPI),
    (&["rails", "puma"], RAILS),
    (&["cargo", "target debug", "target release"], RUST),
    (&["go run"], GO),
    (&["dotnet"], DOTNET),
    (&["spring-boot", "spring", "spring-boot:run"], SPRING),
    (&["bun"], BUN),
    (&["deno"], DENO),
    (&["node"], NODE),
    (&["python", "python3"], PYTHON),
    (&["php"], PHP),
    (&["ruby"], RUBY),
    (&["java"], JAVA),
    (&["postgres"], POSTGRES),
    (&["mysqld"], MYSQL),
    (&["redis-server"], REDIS),
    (&["mongod"], MONGODB),
    (&["docker", "com.docker.backend", "wslrelay"], DOCKER),
];

/// package.json dependency names. A pattern ending in "/" matches any scoped package under it.
const NPM_RULES: &[(&str, Framework)] = &[
    ("@sveltejs/kit", SVELTEKIT),
    ("next", NEXTJS),
    ("nuxt", NUXT),
    ("astro", ASTRO),
    ("@remix-run/", REMIX),
    ("@angular/core", ANGULAR),
    ("react-scripts", REACT),
    ("@nestjs/core", NESTJS),
    ("vite", VITE),
    ("express", EXPRESS),
];

const PY_RULES: &[(&str, Framework)] = &[("django", DJANGO), ("fastapi", FASTAPI), ("flask", FLASK)];

/// Extensions dropped from words so that "vite.js", "node.exe" and "manage.py" match "vite", "node", "manage".
const EXTENSIONS: &[&str] = &[".exe", ".cmd", ".bat", ".js", ".cjs", ".mjs", ".ts", ".py", ".rb", ".php"];

/// Guess the framework/language of a dev server from its command line and working folder.
/// Command-line matches win; a generic runtime (node, bun, python, php, ruby) is refined by project files in `cwd`.
pub fn detect(process_name: &str, cmd: &[String], cwd: Option<&Path>) -> Option<Framework> {
    let by_cmd = match_cmd(process_name, cmd);
    if let Some(fw) = by_cmd.filter(|f| !GENERIC_IDS.contains(&f.id)) {
        // Vite started inside a SvelteKit project is a SvelteKit app.
        let svelte = fw.id == VITE.id
            && cwd.is_some_and(|d| npm_deps(d).iter().any(|dep| dep == "@sveltejs/kit"));
        return Some(if svelte { SVELTEKIT } else { fw });
    }
    let Some(dir) = cwd else { return by_cmd };
    cwd_framework(dir).or(by_cmd).or_else(|| language_fallback(dir))
}

fn match_cmd(process_name: &str, cmd: &[String]) -> Option<Framework> {
    let words = std::iter::once(process_name)
        .chain(cmd.iter().map(String::as_str))
        .flat_map(|s| s.split(|c: char| c.is_whitespace() || matches!(c, '/' | '\\' | '=')))
        .map(|w| strip_ext(&w.to_ascii_lowercase()).to_owned())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let hay = format!(" {words} ");
    CMD_RULES
        .iter()
        .find(|(pats, _)| pats.iter().any(|p| hay.contains(&format!(" {p} "))))
        .map(|(_, fw)| *fw)
}

fn strip_ext(word: &str) -> &str {
    EXTENSIONS.iter().find_map(|ext| word.strip_suffix(ext)).unwrap_or(word)
}

/// Framework signalled by the project files in `dir`, most specific first.
fn cwd_framework(dir: &Path) -> Option<Framework> {
    npm_framework(&npm_deps(dir))
        .or_else(|| is_laravel(dir).then_some(LARAVEL))
        .or_else(|| python_framework(dir))
        .or_else(|| {
            read_small(&dir.join("Gemfile"))
                .is_some_and(|g| g.contains("rails"))
                .then_some(RAILS)
        })
}

/// Language from a project manifest, used only when the command line says nothing.
fn language_fallback(dir: &Path) -> Option<Framework> {
    let has = |f: &str| dir.join(f).is_file();
    if has("Cargo.toml") {
        Some(RUST)
    } else if has("go.mod") {
        Some(GO)
    } else if has_csproj(dir) {
        Some(DOTNET)
    } else if has("package.json") {
        Some(NODE)
    } else if python_text(dir).is_some() {
        Some(PYTHON)
    } else if has("composer.json") {
        Some(PHP)
    } else if has("Gemfile") {
        Some(RUBY)
    } else {
        None
    }
}

fn npm_framework(deps: &[String]) -> Option<Framework> {
    NPM_RULES
        .iter()
        .find(|(pat, _)| deps.iter().any(|d| dep_matches(d, pat)))
        .map(|(_, fw)| *fw)
}

fn dep_matches(dep: &str, pat: &str) -> bool {
    dep == pat || (pat.ends_with('/') && dep.starts_with(pat))
}

fn python_framework(dir: &Path) -> Option<Framework> {
    let text = python_text(dir)?;
    PY_RULES
        .iter()
        .find(|(pkg, _)| text.contains(pkg))
        .map(|(_, fw)| *fw)
}

/// Lowercased pyproject.toml + requirements.txt, or None when neither exists.
fn python_text(dir: &Path) -> Option<String> {
    let text: String = ["pyproject.toml", "requirements.txt"]
        .into_iter()
        .filter_map(|f| read_small(&dir.join(f)))
        .collect();
    (!text.is_empty()).then(|| text.to_ascii_lowercase())
}

fn is_laravel(dir: &Path) -> bool {
    json_file(dir, "composer.json").is_some_and(|c| {
        ["require", "require-dev"]
            .into_iter()
            .any(|k| c.get(k).and_then(|r| r.get("laravel/framework")).is_some())
    })
}

/// Dependency names from package.json; empty when the file is missing or invalid.
fn npm_deps(dir: &Path) -> Vec<String> {
    let Some(pkg) = json_file(dir, "package.json") else {
        return Vec::new();
    };
    ["dependencies", "devDependencies"]
        .into_iter()
        .filter_map(|k| pkg.get(k)?.as_object())
        .flat_map(|deps| deps.keys().cloned())
        .collect()
}

fn json_file(dir: &Path, name: &str) -> Option<serde_json::Value> {
    serde_json::from_str(&read_small(&dir.join(name))?).ok()
}

fn has_csproj(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.path().extension().is_some_and(|x| x == "csproj"))
}

/// Reads at most 256 KiB, so a huge file in a project folder cannot slow down a scan.
fn read_small(path: &Path) -> Option<String> {
    const LIMIT: u64 = 256 * 1024;
    let mut text = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(LIMIT)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    /// Folder under the system temp dir, removed on drop (also after a failed assert).
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("portpeek-detect-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn write(&self, file: &str, text: &str) {
            fs::write(self.0.join(file), text).unwrap();
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Framework id for a fake process, or None.
    fn id(process: &str, cmd: &[&str], cwd: Option<&Path>) -> Option<&'static str> {
        let cmd: Vec<String> = cmd.iter().map(|s| s.to_string()).collect();
        detect(process, &cmd, cwd).map(|f| f.id)
    }

    #[test]
    fn js_frameworks_from_command_line() {
        assert_eq!(id("node.exe", &["C:\\app\\node_modules\\next\\dist\\bin\\next", "dev"], None), Some("nextjs"));
        assert_eq!(id("node", &["/usr/x/node_modules/vite/bin/vite.js"], None), Some("vite"));
        assert_eq!(id("node", &["/app/node_modules/.bin/nuxi", "dev"], None), Some("nuxt"));
        assert_eq!(id("node", &["astro", "dev"], None), Some("astro"));
        assert_eq!(id("node", &["ng", "serve"], None), Some("angular"));
        assert_eq!(id("node", &["react-scripts", "start"], None), Some("react"));
        assert_eq!(id("node", &["svelte-kit", "dev"], None), Some("sveltekit"));
        assert_eq!(id("node", &["nest", "start", "--watch"], None), Some("nestjs"));
        assert_eq!(id("node", &["remix", "dev"], None), Some("remix"));
        assert_eq!(id("node", &["react-router", "dev"], None), Some("remix"));
        assert_eq!(id("bun", &["run", "dev"], None), Some("bun"));
        assert_eq!(id("deno.exe", &["run", "main.ts"], None), Some("deno"));
    }

    #[test]
    fn server_side_frameworks_from_command_line() {
        assert_eq!(id("php", &["artisan", "serve"], None), Some("laravel"));
        assert_eq!(id("php.exe", &["-S", "localhost:8000"], None), Some("php"));
        assert_eq!(id("python.exe", &["manage.py", "runserver"], None), Some("django"));
        assert_eq!(id("python", &["-m", "flask", "run"], None), Some("flask"));
        assert_eq!(id("python", &["-m", "uvicorn", "main:app"], None), Some("fastapi"));
        assert_eq!(id("python.exe", &["script.py"], None), Some("python"));
        assert_eq!(id("ruby", &["bin/rails", "server"], None), Some("rails"));
        assert_eq!(id("app.exe", &["C:\\proj\\target\\debug\\app.exe"], None), Some("rust"));
        assert_eq!(id("cargo", &["run"], None), Some("rust"));
        assert_eq!(id("go", &["run", "."], None), Some("go"));
        assert_eq!(id("dotnet", &["MyApi.dll"], None), Some("dotnet"));
        assert_eq!(id("mvn", &["spring-boot:run"], None), Some("spring"));
        assert_eq!(id("java.exe", &["-jar", "C:\\apps\\app.jar"], None), Some("java"));
    }

    #[test]
    fn services_from_process_name() {
        assert_eq!(id("postgres.exe", &[], None), Some("postgres"));
        assert_eq!(id("mysqld.exe", &[], None), Some("mysql"));
        assert_eq!(id("redis-server.exe", &[], None), Some("redis"));
        assert_eq!(id("mongod.exe", &[], None), Some("mongodb"));
        assert_eq!(id("com.docker.backend.exe", &[], None), Some("docker"));
        assert_eq!(id("wslrelay.exe", &[], None), Some("docker"));
    }

    #[test]
    fn matching_is_case_insensitive_and_unknown_is_none() {
        assert_eq!(id("NODE.EXE", &["NEXT", "DEV"], None), Some("nextjs"));
        assert_eq!(id("svchost", &["-k"], None), None);
        assert_eq!(id("myapp", &[], None), None);
    }

    #[test]
    fn specific_framework_beats_generic_node() {
        let dir = TempDir::new("specific");
        dir.write("package.json", r#"{"dependencies":{"express":"^4"}}"#);
        // The command names Next.js, so it wins over the express dependency in cwd.
        assert_eq!(id("node", &["node_modules/next/dist/bin/next", "dev"], Some(dir.path())), Some("nextjs"));
        // Plain node: the project's express dependency refines it.
        assert_eq!(id("node", &["server.js"], Some(dir.path())), Some("express"));
    }

    #[test]
    fn vite_inside_sveltekit_project_is_sveltekit() {
        let dir = TempDir::new("svelte");
        dir.write("package.json", r#"{"devDependencies":{"@sveltejs/kit":"2","vite":"5"}}"#);
        assert_eq!(id("node", &["node_modules/vite/bin/vite.js", "dev"], Some(dir.path())), Some("sveltekit"));
    }

    #[test]
    fn cwd_manifests_identify_generic_commands() {
        let next = TempDir::new("next");
        next.write("package.json", r#"{"dependencies":{"next":"15","react":"19"}}"#);
        assert_eq!(id("node", &["server.js"], Some(next.path())), Some("nextjs"));

        let laravel = TempDir::new("laravel");
        laravel.write("composer.json", r#"{"require":{"laravel/framework":"^11"}}"#);
        assert_eq!(id("php", &["-S", "localhost:8000"], Some(laravel.path())), Some("laravel"));

        let django = TempDir::new("django");
        django.write("requirements.txt", "Django==5.0\n");
        assert_eq!(id("python", &["app.py"], Some(django.path())), Some("django"));

        let rails = TempDir::new("rails");
        rails.write("Gemfile", "gem 'rails'\n");
        assert_eq!(id("ruby", &["bin/app"], Some(rails.path())), Some("rails"));
    }

    #[test]
    fn manifests_without_a_command_identify_the_language() {
        let rust = TempDir::new("rust");
        rust.write("Cargo.toml", "[package]\nname = \"x\"\n");
        assert_eq!(id("myapp", &[], Some(rust.path())), Some("rust"));
        // A generic node command is not replaced by the Cargo.toml language.
        assert_eq!(id("node", &["server.js"], Some(rust.path())), Some("node"));

        let go = TempDir::new("go");
        go.write("go.mod", "module x\n");
        assert_eq!(id("server", &[], Some(go.path())), Some("go"));

        let dotnet = TempDir::new("dotnet");
        dotnet.write("Api.csproj", "<Project/>");
        assert_eq!(id("api", &[], Some(dotnet.path())), Some("dotnet"));

        let plain = TempDir::new("plain");
        plain.write("package.json", r#"{"name":"x"}"#);
        assert_eq!(id("myapp", &[], Some(plain.path())), Some("node"));

        let empty = TempDir::new("empty");
        assert_eq!(id("myapp", &[], Some(empty.path())), None);
    }
}
