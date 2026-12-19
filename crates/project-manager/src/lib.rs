//! Puntos de restauración y ZIP de proyectos. Los puntos se guardan en `.himiko/versions/<id>/`.
use file_manager::Sandbox;
use himiko_core::{HimikoError, Result};
use std::fs;
use std::io::{Read, Write};

const VERSIONS: &str = ".himiko/versions";

fn io<T, E: std::fmt::Display>(r: std::result::Result<T, E>) -> Result<T> {
    r.map_err(|e| HimikoError::NotFound(e.to_string()))
}

/// Guarda una copia de los archivos indicados (los que existan). Devuelve el id del punto.
pub fn create_restore_point(sb: &Sandbox, id: &str, files: &[String]) -> Result<String> {
    if id.is_empty() || id.contains(['/', '\\', '.']) {
        return Err(HimikoError::Security(
            "id de punto de restauración inválido".into(),
        ));
    }
    let base = format!("{VERSIONS}/{id}");
    sb.create_dir(&base)?;
    let mut manifest = String::new();
    for f in files {
        if let Ok(content) = sb.read(f) {
            sb.write(&format!("{base}/files/{f}"), &content)?;
            manifest.push_str(&format!("{f}\n"));
        }
    }
    sb.write(&format!("{base}/manifest.txt"), &manifest)?;
    Ok(id.to_string())
}

/// Restaura los archivos guardados en el punto. No borra archivos creados después.
pub fn restore(sb: &Sandbox, id: &str) -> Result<Vec<String>> {
    let base = format!("{VERSIONS}/{id}");
    let manifest = sb.read(&format!("{base}/manifest.txt"))?;
    let mut restored = vec![];
    for f in manifest.lines().filter(|l| !l.is_empty()) {
        sb.write(f, &sb.read(&format!("{base}/files/{f}"))?)?;
        restored.push(f.to_string());
    }
    Ok(restored)
}

pub fn export_zip(sb: &Sandbox) -> Result<Vec<u8>> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for e in sb.tree()?.into_iter().filter(|e| !e.is_dir) {
        if let Ok(bytes) = fs::read(sb.root().join(&e.path)) {
            io(w.start_file(&e.path, opts))?;
            io(w.write_all(&bytes))?;
        }
    }
    Ok(io(w.finish())?.into_inner())
}

/// Importa un ZIP; cada entrada pasa por `Sandbox::resolve`, que bloquea "zip slip".
pub fn import_zip(sb: &Sandbox, data: &[u8]) -> Result<usize> {
    let mut z = io(zip::ZipArchive::new(std::io::Cursor::new(data)))?;
    let mut n = 0;
    for i in 0..z.len() {
        let mut f = io(z.by_index(i))?;
        if f.is_dir() {
            continue;
        }
        let name = f.name().to_string();
        let mut buf = String::new();
        if f.read_to_string(&mut buf).is_ok() {
            sb.write(&name, &buf)?;
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sb() -> (tempfile::TempDir, Sandbox) {
        let d = tempfile::tempdir().unwrap();
        let s = Sandbox::new(d.path()).unwrap();
        (d, s)
    }

    #[test]
    fn restore_point_roundtrip() {
        let (_d, s) = sb();
        s.write("a.txt", "v1").unwrap();
        create_restore_point(&s, "rp1", &["a.txt".into()]).unwrap();
        s.write("a.txt", "v2").unwrap();
        assert_eq!(restore(&s, "rp1").unwrap(), vec!["a.txt"]);
        assert_eq!(s.read("a.txt").unwrap(), "v1");
    }

    #[test]
    fn rejects_bad_ids() {
        let (_d, s) = sb();
        assert!(create_restore_point(&s, "../x", &[]).is_err());
    }

    #[test]
    fn zip_roundtrip() {
        let (_d, a) = sb();
        a.write("src/x.txt", "hola").unwrap();
        let z = export_zip(&a).unwrap();
        let (_d2, b) = sb();
        assert_eq!(import_zip(&b, &z).unwrap(), 1);
        assert_eq!(b.read("src/x.txt").unwrap(), "hola");
    }

    #[test]
    fn zip_slip_is_blocked() {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        w.start_file("../evil.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"x").unwrap();
        let data = w.finish().unwrap().into_inner();
        let (_d, s) = sb();
        assert!(import_zip(&s, &data).is_err());
    }
}
