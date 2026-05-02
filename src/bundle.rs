use std::fs;
use std::io;
use std::path::Path;

use crate::error::Result;
use crate::types::Bundle;

pub fn write_bundle(path: &Path, bundle: &Bundle) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|err| {
                io::Error::new(
                    err.kind(),
                    format!(
                        "failed to create parent directories for {}: {err}",
                        path.display()
                    ),
                )
            })?;
        }
    }

    let payload = serde_json::to_string_pretty(bundle)?;
    fs::write(path, payload).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("failed to write bundle {}: {err}", path.display()),
        )
    })?;

    Ok(())
}
