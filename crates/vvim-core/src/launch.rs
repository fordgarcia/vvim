// SPDX-License-Identifier: GPL-3.0-or-later
//! Launch configs: a named program with its arguments, environment and working folder,
//! shared by Run (`Alt+R`) and Debug (`F5`). They come from a project's
//! `.vscode/launch.json` (`from_vscode`; ported from TileIDE).
//! Values may use VS Code's variables (`${workspaceFolder}`, `${file}`, `${env:HOME}` …);
//! a relative `program` or `cwd` is taken from the workspace folder, as VS Code does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Launch {
    pub name: String,
    /// A source file (run or debugged as `Alt+R`/`F5` would) or an executable.
    pub program: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    /// Default: where the file's own run would happen (its folder, or its Cargo project).
    pub cwd: Option<String>,
}

/// A launch config with its variables filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: Option<PathBuf>,
}

/// What `${…}` variables refer to: the workspace folder and the focused file.
pub struct Context<'a> {
    pub folder: Option<&'a Path>,
    pub file: Option<&'a Path>,
}

impl Launch {
    pub fn resolve(&self, at: &Context) -> Result<Resolved, String> {
        let fill = |text: &str| substitute(text, at).map_err(|e| format!("{}: {e}", self.name));
        let absolute = |text: &str| -> Result<PathBuf, String> {
            let path = PathBuf::from(fill(text)?);
            Ok(match at.folder {
                Some(folder) if path.is_relative() => folder.join(path),
                _ => path,
            })
        };
        if self.program.is_empty() {
            return Err(format!("{}: no program", self.name));
        }
        Ok(Resolved {
            name: self.name.clone(),
            program: absolute(&self.program)?,
            args: self.args.iter().map(|a| fill(a)).collect::<Result<_, _>>()?,
            env: self.env.iter().map(|(k, v)| Ok((k.clone(), fill(v)?))).collect::<Result<_, String>>()?,
            cwd: self.cwd.as_deref().map(absolute).transpose()?,
        })
    }
}

/// Fills VS Code's variables in `text`. An unknown variable, or one that needs a file
/// or folder that isn't there, is an error (running with a literal `${file}` would only
/// confuse).
pub fn substitute(text: &str, at: &Context) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find('}').ok_or_else(|| format!("unclosed ${{ in \"{text}\""))?;
        out.push_str(&variable(&after[..end], at)?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn variable(name: &str, at: &Context) -> Result<String, String> {
    if let Some(var) = name.strip_prefix("env:") {
        return Ok(std::env::var(var).unwrap_or_default());
    }
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let name_of = |p: &Path| p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let folder = || at.folder.ok_or_else(|| format!("${{{name}}} needs a workspace folder (Alt+D)"));
    let file = || at.file.ok_or_else(|| format!("${{{name}}} needs a focused file"));
    Ok(match name {
        "workspaceFolder" | "workspaceRoot" => text(folder()?),
        "workspaceFolderBasename" => name_of(folder()?),
        "file" => text(file()?),
        "fileBasename" => name_of(file()?),
        "fileBasenameNoExtension" => file()?.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
        "fileExtname" => file()?.extension().map_or_else(String::new, |e| format!(".{}", e.to_string_lossy())),
        "fileDirname" => file()?.parent().map_or_else(String::new, text),
        "relativeFile" => {
            let file = file()?;
            text(at.folder.and_then(|f| file.strip_prefix(f).ok()).unwrap_or(file))
        }
        "userHome" => std::env::var("HOME").unwrap_or_default(),
        "cwd" => std::env::current_dir().map(|d| text(&d)).unwrap_or_default(),
        "pathSeparator" | "/" => "/".into(),
        other => return Err(format!("${{{other}}} is not a variable VVIM knows")),
    })
}

/// Whether `path` is an executable file (not a source file to run through a runner).
pub fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// VS Code's JSON with comments and trailing commas → plain JSON.
pub fn strip_jsonc(text: &str) -> String {
    let no_comments = scan(text, |chars, i, out| match (chars[*i], chars.get(*i + 1)) {
        ('/', Some('/')) => {
            while *i < chars.len() && chars[*i] != '\n' {
                *i += 1;
            }
        }
        ('/', Some('*')) => {
            *i += 2;
            while *i + 1 < chars.len() && !(chars[*i] == '*' && chars[*i + 1] == '/') {
                *i += 1;
            }
            *i += 2;
        }
        (c, _) => {
            out.push(c);
            *i += 1;
        }
    });
    // A comma whose next non-space character closes the object or array is dropped.
    scan(&no_comments, |chars, i, out| {
        let closes = chars[*i] == ',' && chars[*i + 1..].iter().find(|c| !c.is_whitespace()).is_some_and(|c| *c == '}' || *c == ']');
        if !closes {
            out.push(chars[*i]);
        }
        *i += 1;
    })
}

/// Copies `text`, passing everything outside string literals to `outside`, which
/// appends what it keeps and advances the index.
fn scan(text: &str, mut outside: impl FnMut(&[char], &mut usize, &mut String)) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '"' {
            outside(&chars, &mut i, &mut out);
            continue;
        }
        out.push('"');
        i += 1;
        while i < chars.len() {
            let c = chars[i];
            out.push(c);
            i += 1;
            if c == '\\' && i < chars.len() {
                out.push(chars[i]);
                i += 1;
            } else if c == '"' {
                break;
            }
        }
    }
    out
}

/// A project's `.vscode/launch.json`: its `launch` configurations with a
/// `program`, read for the common fields (name, program, args, env, cwd). Others (attach,
/// a Python `module`, compounds) are named in the second list, as they can't be used.
pub fn from_vscode(text: &str) -> Result<(Vec<Launch>, Vec<String>), String> {
    let json: Value = serde_json::from_str(&strip_jsonc(text.trim_start_matches('\u{feff}'))).map_err(|e| format!("launch.json: {e}"))?;
    let (mut used, mut skipped) = (Vec::new(), Vec::new());
    let strings = |v: &Value| -> Vec<String> {
        match v {
            Value::Array(items) => items.iter().filter_map(|i| i.as_str().map(String::from)).collect(),
            // Node's launch configs accept one string; it's split like a shell would.
            Value::String(s) => s.split_whitespace().map(String::from).collect(),
            _ => Vec::new(),
        }
    };
    for config in json["configurations"].as_array().into_iter().flatten() {
        let name = config["name"].as_str().unwrap_or("unnamed").to_string();
        match (config["request"].as_str(), config["program"].as_str()) {
            (Some("launch") | None, Some(program)) => {
                let mut env: std::collections::BTreeMap<String, String> = config["env"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| v.to_string(), String::from))).collect();
                // cppdbg's form: `environment: [{ name, value }]`.
                for pair in config["environment"].as_array().into_iter().flatten() {
                    if let (Some(k), Some(v)) = (pair["name"].as_str(), pair["value"].as_str()) {
                        env.insert(k.into(), v.into());
                    }
                }
                used.push(Launch { name, program: program.into(), args: strings(&config["args"]), env, cwd: config["cwd"].as_str().map(String::from) });
            }
            _ => skipped.push(name),
        }
    }
    Ok((used, skipped))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn reads_launch_json() {
        let text = r#"{
            // comments and trailing commas, as VS Code writes them
            "version": "0.2.0",
            "configurations": [
                { "name": "App", "type": "debugpy", "request": "launch", "program": "${workspaceFolder}/app.py",
                  "args": ["--port", "80"], "env": { "DEBUG": "1", "N": 2 }, "cwd": "${workspaceFolder}/run", },
                { "name": "Native", "type": "cppdbg", "request": "launch", "program": "build/app", "args": "-v -x",
                  "environment": [{ "name": "K", "value": "v" }] },
                { "name": "Attach", "type": "debugpy", "request": "attach", "connect": { "port": 5678 } },
                { "name": "Module", "type": "debugpy", "request": "launch", "module": "flask" },
            ],
        }"#;
        let (used, skipped) = from_vscode(text).unwrap();
        assert_eq!(skipped, ["Attach", "Module"]);
        assert_eq!((used[0].args.as_slice(), used[0].cwd.as_deref()), (&["--port".to_string(), "80".into()][..], Some("${workspaceFolder}/run")));
        assert_eq!(used[0].env.get("N").map(String::as_str), Some("2"));
        assert_eq!((used[1].args.as_slice(), used[1].env.get("K").map(String::as_str)), (&["-v".to_string(), "-x".into()][..], Some("v")));
    }

    #[test]
    fn jsonc_comments_and_trailing_commas_go() {
        let text = "{\n // a comment\n \"a\": \"//not a comment\", /* block */ \"b\": [1, 2,],\n}";
        assert_eq!(serde_json::from_str::<serde_json::Value>(&strip_jsonc(text)).unwrap(), json!({"a": "//not a comment", "b": [1, 2]}));
        assert_eq!(serde_json::from_str::<serde_json::Value>(&strip_jsonc("{\"s\": \"q\\\"uote, }\"}")).unwrap(), json!({"s": "q\"uote, }"}));
    }

    use super::*;

    #[test]
    fn fills_variables_and_relative_paths() {
        let launch = Launch {
            name: "app".into(),
            program: "src/${fileBasename}".into(),
            args: vec!["--in".into(), "${workspaceFolder}/data".into(), "${fileBasenameNoExtension}${fileExtname}".into()],
            env: BTreeMap::from([("MODE".into(), "${workspaceFolderBasename}".into())]),
            cwd: Some("out".into()),
        };
        let at = Context { folder: Some(Path::new("/w/proj")), file: Some(Path::new("/w/proj/src/main.py")) };
        let r = launch.resolve(&at).unwrap();
        assert_eq!(r.program, PathBuf::from("/w/proj/src/main.py"));
        assert_eq!(r.args, ["--in", "/w/proj/data", "main.py"]);
        assert_eq!(r.env, [("MODE".to_string(), "proj".to_string())]);
        assert_eq!(r.cwd, Some(PathBuf::from("/w/proj/out")));
    }

    #[test]
    fn missing_context_and_unknown_variables_fail() {
        let none = Context { folder: None, file: None };
        assert!(substitute("${file}", &none).unwrap_err().contains("focused file"));
        assert!(substitute("${workspaceFolder}", &none).unwrap_err().contains("workspace folder"));
        assert!(substitute("${command:pickProcess}", &none).unwrap_err().contains("not a variable"));
        assert!(substitute("${oops", &none).is_err());
        assert_eq!(substitute("plain $HOME", &none).unwrap(), "plain $HOME");
    }
}
