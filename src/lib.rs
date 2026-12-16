//! Protobuf to Zod Schema Converter
//!
//! This library provides functionality to convert Protocol Buffer (protobuf) definitions
//! to Zod schemas. It includes a parser for protobuf files, an intermediate representation,
//! and a generator for Zod schemas.

use log::warn;
use parser::ast::ProtoFile;
use parser::parse_proto_file;
use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

pub mod parser;
pub mod visitor;
pub mod generator;

/// Errors that can occur during the conversion process
#[derive(Debug)]
pub enum ConversionError {
    FileReadError(std::io::Error),
    ParseError(String),
    GenerationError(String),
}

impl fmt::Display for ConversionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConversionError::FileReadError(err) => write!(f, "File read error: {}", err),
            ConversionError::ParseError(msg) => write!(f, "Parse error: {}", msg),
            ConversionError::GenerationError(msg) => write!(f, "Generation error: {}", msg),
        }
    }
}

impl Error for ConversionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ConversionError::FileReadError(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for ConversionError {
    fn from(err: std::io::Error) -> Self {
        ConversionError::FileReadError(err)
    }
}

/// Parses `entry` and every file it imports, imports first.
pub fn load_proto_with_imports(entry: &Path) -> Result<Vec<ProtoFile>, ConversionError> {
    let root_dir = entry.parent().unwrap_or(Path::new("")).to_path_buf();
    let mut seen = HashSet::new();
    let mut loaded = Vec::new();
    load_recursive(entry, &root_dir, &mut seen, &mut loaded)?;
    Ok(loaded)
}

fn load_recursive(
    path: &Path,
    root_dir: &Path,
    seen: &mut HashSet<PathBuf>,
    loaded: &mut Vec<ProtoFile>,
) -> Result<(), ConversionError> {
    let canonical = path.canonicalize()?;
    if !seen.insert(canonical.clone()) {
        return Ok(());
    }

    let content = fs::read_to_string(&canonical)?;
    let proto_file = parse_proto_file(&content)
        .map_err(|e| ConversionError::ParseError(format!("{}: {}", path.display(), e)))?;

    let file_dir = canonical.parent().unwrap_or(root_dir);
    for import in &proto_file.imports {
        let found = [file_dir, root_dir]
            .iter()
            .map(|dir| dir.join(&import.path))
            .find(|candidate| candidate.is_file());
        match found {
            Some(import_path) => load_recursive(&import_path, root_dir, seen, loaded)?,
            // Well-known types like google/protobuf/*.proto are usually not on disk.
            None => warn!(
                "Import '{}' from {} not found, skipping it",
                import.path,
                path.display()
            ),
        }
    }

    loaded.push(proto_file);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use generator::zod_generator::generate_zod_schemas;

    #[test]
    fn loads_imported_files_first_and_resolves_qualified_types() {
        let dir = std::env::temp_dir().join(format!("p2z_imports_{}", std::process::id()));
        fs::create_dir_all(dir.join("common")).unwrap();
        fs::write(
            dir.join("common/address.proto"),
            "syntax = \"proto3\";\npackage common;\nmessage Address { string street = 1; }\n",
        )
        .unwrap();
        fs::write(
            dir.join("user.proto"),
            "syntax = \"proto3\";\npackage app;\nimport \"common/address.proto\";\nimport \"google/protobuf/missing.proto\";\nmessage User {\n  common.Address home = 1;\n  map<string, common.Address> others = 2;\n}\n",
        )
        .unwrap();

        let files = load_proto_with_imports(&dir.join("user.proto")).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        let packages: Vec<_> = files.iter().map(|f| f.package.as_deref()).collect();
        assert_eq!(packages, [Some("common"), Some("app")]);

        let zod = generate_zod_schemas(&files);
        let address_at = zod.find("const Address").unwrap();
        let user_at = zod.find("const User").unwrap();
        assert!(address_at < user_at);
        assert!(zod.contains("  home: Address.optional(),"));
        assert!(zod.contains("  others: z.record(z.string(), Address).optional(),"));
    }
}
