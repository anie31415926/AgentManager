// Detect stale local builds even if Cargo.toml has not changed. Not a signature.
use std::{fs, io, path::Path};

pub fn inputs(root: &Path) -> io::Result<String> {
    let mut paths = vec![
        "Cargo.toml".into(),
        "Cargo.lock".into(),
        "build.rs".into(),
        "package.json".into(),
        "package-lock.json".into(),
    ];
    for dir in ["src", "src/providers", "ui", "bridge", "static"] {
        for entry in fs::read_dir(root.join(dir))? {
            let file = entry?;
            if file.file_type()?.is_file() {
                paths.push(Path::new(dir).join(file.file_name()));
            }
        }
    }
    paths.sort();
    let mut hash = 0xcbf29ce484222325u64;
    for path in paths {
        let bytes = fs::read(root.join(&path))?;
        for b in path
            .to_string_lossy()
            .bytes()
            .chain([0])
            .chain(bytes)
            .chain([0])
        {
            hash = (hash ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
    Ok(format!("{hash:016x}"))
}
