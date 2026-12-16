use log::{error, info};
use protobuf_to_zod::generator::zod_generator::generate_zod_schemas;
use protobuf_to_zod::load_proto_with_imports;
use std::error::Error;
use std::path::PathBuf;

const USAGE: &str = "usage: protobuf_to_zod [-I <folder>]... [file.proto]";

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let (proto_path, include_dirs) =
        parse_args(std::env::args().skip(1)).map_err(|e| format!("{e} ({USAGE})"))?;
    let proto_path = proto_path.unwrap_or_else(|| {
        [env!("CARGO_MANIFEST_DIR"), "files", "logdservice.proto"]
            .iter()
            .collect()
    });

    info!(
        "Reading Protobuf file and its imports from: {}",
        proto_path.display()
    );

    let proto_files = load_proto_with_imports(&proto_path, &include_dirs).map_err(|e| {
        error!("Failed to load '{}': {}", proto_path.display(), e);
        format!("Failed to load '{}': {}", proto_path.display(), e)
    })?;

    info!("Successfully parsed {} Protobuf file(s)", proto_files.len());
    info!("Parsed content: {:#?}", proto_files);

    let zod_schemas = generate_zod_schemas(&proto_files);
    println!("Generated Zod schemas:\n{}", zod_schemas);

    Ok(())
}

fn parse_args(
    mut args: impl Iterator<Item = String>,
) -> Result<(Option<PathBuf>, Vec<PathBuf>), String> {
    let mut proto_path = None;
    let mut include_dirs = Vec::new();

    while let Some(arg) = args.next() {
        if arg == "-I" {
            let dir = args.next().ok_or("-I needs a folder")?;
            include_dirs.push(PathBuf::from(dir));
        } else if let Some(dir) = arg.strip_prefix("-I") {
            include_dirs.push(PathBuf::from(dir));
        } else if arg.starts_with('-') {
            return Err(format!("unknown option '{arg}'"));
        } else if proto_path.replace(PathBuf::from(&arg)).is_some() {
            return Err("only one .proto file can be given".to_string());
        }
    }

    Ok((proto_path, include_dirs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn parses_both_include_forms_and_the_proto_path() {
        let (path, dirs) =
            parse_args(args(&["-I", "protos", "user.proto", "-Ithird_party"])).unwrap();
        assert_eq!(path, Some(PathBuf::from("user.proto")));
        assert_eq!(
            dirs,
            [PathBuf::from("protos"), PathBuf::from("third_party")]
        );
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(parse_args(args(&["-I"])).is_err());
        assert!(parse_args(args(&["--out", "x"])).is_err());
        assert!(parse_args(args(&["a.proto", "b.proto"])).is_err());
    }
}
