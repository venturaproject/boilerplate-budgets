use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

const RULES: &[(&str, &[&str])] = &[
    (
        "domain",
        &[
            "crate::application",
            "crate::infrastructure",
            "axum::",
            "sqlx::",
            "tower_http::",
        ],
    ),
    (
        "application",
        &["crate::infrastructure", "axum::", "sqlx::", "tower_http::"],
    ),
];

fn main() -> ExitCode {
    let source_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut violations = Vec::new();

    for (layer, forbidden) in RULES {
        let layer_path = source_root.join(layer);
        if let Err(error) = scan_layer(&source_root, &layer_path, forbidden, &mut violations) {
            eprintln!("Could not scan {}: {error}", layer_path.display());
            return ExitCode::FAILURE;
        }
    }

    if violations.is_empty() {
        println!("Architecture check passed (domain → application → infrastructure).");
        ExitCode::SUCCESS
    } else {
        eprintln!("Architecture boundary violations:");
        for violation in violations {
            eprintln!("- {violation}");
        }
        ExitCode::FAILURE
    }
}

fn scan_layer(
    source_root: &Path,
    directory: &Path,
    forbidden: &[&str],
    violations: &mut Vec<String>,
) -> std::io::Result<()> {
    if !directory.exists() {
        return Ok(());
    }

    let mut entries = fs::read_dir(directory)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.path());

    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            scan_layer(source_root, &path, forbidden, violations)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let contents = fs::read_to_string(&path)?;
            for token in forbidden {
                if contents.contains(token) {
                    let relative = path.strip_prefix(source_root).unwrap_or(&path);
                    violations.push(format!(
                        "{}: forbidden dependency `{token}`",
                        relative.display()
                    ));
                }
            }
        }
    }
    Ok(())
}
