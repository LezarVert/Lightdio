//! Cache d'artwork : extraction, redimensionnement, stockage disque.

use std::path::Path;

use image::imageops::FilterType;
use uuid::Uuid;

/// Tailles générées pour chaque pochette.
pub const GRID: u32 = 256;
pub const FULL: u32 = 1000;

/// Enregistre les deux tailles et retourne la clé de cache.
///
/// La clé est dérivée du contenu : deux albums partageant la même image
/// ne stockent qu'une seule fois le fichier.
pub fn store(directory: &Path, bytes: &[u8]) -> Option<String> {
    let key = Uuid::new_v5(&Uuid::NAMESPACE_OID, bytes).to_string();

    if directory.join(format!("{key}-{FULL}.jpg")).is_file() {
        return Some(key);
    }

    let image = image::load_from_memory(bytes).ok()?;

    for size in [GRID, FULL] {
        write_jpeg(&image, directory, &key, size)?;
    }

    Some(key)
}

pub fn read(directory: &Path, key: &str, size: u32) -> Option<Vec<u8>> {
    if size != GRID && size != FULL {
        return None;
    }
    std::fs::read(directory.join(format!("{key}-{size}.jpg"))).ok()
}

fn write_jpeg(source: &image::DynamicImage, directory: &Path, key: &str, max: u32) -> Option<()> {
    let resized = if source.width() > max || source.height() > max {
        source.resize(max, max, FilterType::Lanczos3)
    } else {
        source.clone()
    };

    let file = std::fs::File::create(directory.join(format!("{key}-{max}.jpg"))).ok()?;
    let mut writer = std::io::BufWriter::new(file);
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 82);
    encoder.encode_image(&resized).ok()?;
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    fn png_bytes() -> Vec<u8> {
        let image = ImageBuffer::from_fn(32, 32, |x, y| Rgb([x as u8, y as u8, 128u8]));
        let mut buffer = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut buffer, image::ImageFormat::Png)
            .unwrap();
        buffer.into_inner()
    }

    #[test]
    fn stocke_et_relit_deux_tailles() {
        let directory = std::env::temp_dir().join(format!("lightdio-art-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();

        let key = store(&directory, &png_bytes()).expect("pochette enregistrée");
        assert!(read(&directory, &key, GRID).is_some());
        assert!(read(&directory, &key, FULL).is_some());
        assert!(read(&directory, &key, 999).is_none());

        // Deux appels avec la même image renvoient la même clé (déduplication).
        assert_eq!(
            store(&directory, &png_bytes()).as_deref(),
            Some(key.as_str())
        );

        let _ = std::fs::remove_dir_all(&directory);
    }
}
