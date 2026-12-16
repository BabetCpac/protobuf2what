use log::{error, info};
use protobuf_to_zod::generator::zod_generator::generate_zod_schemas;
use protobuf_to_zod::load_proto_with_imports;
use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let proto_path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            [env!("CARGO_MANIFEST_DIR"), "files", "logdservice.proto"]
                .iter()
                .collect()
        });

    info!(
        "Reading Protobuf file and its imports from: {}",
        proto_path.display()
    );

    let proto_files = load_proto_with_imports(&proto_path).map_err(|e| {
        error!("Failed to load '{}': {}", proto_path.display(), e);
        format!("Failed to load '{}': {}", proto_path.display(), e)
    })?;

    info!("Successfully parsed {} Protobuf file(s)", proto_files.len());
    info!("Parsed content: {:#?}", proto_files);

    let zod_schemas = generate_zod_schemas(&proto_files);
    println!("Generated Zod schemas:\n{}", zod_schemas);

    Ok(())
}
