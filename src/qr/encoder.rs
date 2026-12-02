use qrcode::QrCode;
use crate::qr::types::QrForm;

pub type QrMatrix = Vec<Vec<bool>>;

/// Encoding failure. Messages are translated at display time
/// (see [`EncoderError::message`]) so they follow language changes.
#[derive(Debug, Clone)]
pub enum EncoderError {
    /// Nothing to encode.
    EmptyData,
    /// Data exceeds the Micro QR capacity (length in bytes).
    MicroTooLong(usize),
    /// Error reported by the underlying encoder.
    Backend(String),
}

impl EncoderError {
    pub fn message(&self, lang: &crate::lang::Lang) -> String {
        match self {
            Self::EmptyData       => lang.t("errors.empty_data"),
            Self::MicroTooLong(n) => lang.tf("errors.micro_too_long", &[("n", &n.to_string())]),
            Self::Backend(e)      => lang.tf("errors.encoder", &[("error", e)]),
        }
    }
}

/// Encode QR content into a boolean matrix (true = dark module).
pub fn encode(form: &QrForm) -> Result<QrMatrix, EncoderError> {
    if form.use_micro_qr {
        return encode_micro(form);
    }
    encode_standard(form)
}

fn encode_standard(form: &QrForm) -> Result<QrMatrix, EncoderError> {
    let data = form.to_qr_string();
    if data.is_empty() {
        return Err(EncoderError::EmptyData);
    }
    let code = QrCode::with_error_correction_level(data.as_bytes(), form.ec_level.to_qrcode())
        .map_err(|e| EncoderError::Backend(e.to_string()))?;

    let width = code.width();
    // Extract modules directly as Color values (avoids image crate version conflict)
    let colors = code.to_colors();
    let matrix: QrMatrix = colors
        .chunks(width)
        .map(|row| row.iter().map(|c| *c == qrcode::Color::Dark).collect())
        .collect();

    Ok(matrix)
}

fn encode_micro(form: &QrForm) -> Result<QrMatrix, EncoderError> {
    let data = form.to_qr_string();
    if data.is_empty() {
        return Err(EncoderError::EmptyData);
    }
    super::micro_qr::encode(data.as_bytes())
        .map_err(|e| EncoderError::MicroTooLong(e.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qr::types::QrContentType;

    fn text(t: &str, micro: bool) -> QrForm {
        QrForm { content_type: QrContentType::Text, text: t.into(), use_micro_qr: micro, ..QrForm::default() }
    }

    /// Motif de repérage 7 × 7 en haut à gauche : bord sombre, anneau clair, centre sombre.
    fn has_finder(m: &QrMatrix) -> bool {
        (0..7).all(|i| m[0][i] && m[6][i] && m[i][0] && m[i][6]) && !m[1][1] && m[3][3]
    }

    #[test]
    fn standard_code_is_square_with_finder_pattern() {
        let m = encode(&text("https://rusty-suite.com", false)).unwrap();
        assert!(m.len() >= 21 && m.iter().all(|row| row.len() == m.len()));
        assert!(has_finder(&m));
        // Même contenu, même code (aucun aléa).
        assert_eq!(m, encode(&text("https://rusty-suite.com", false)).unwrap());
    }

    #[test]
    fn empty_content_is_refused() {
        assert!(matches!(encode(&text("", false)), Err(EncoderError::EmptyData)));
        assert!(matches!(encode(&text("", true)), Err(EncoderError::EmptyData)));
    }

    #[test]
    fn micro_qr_size_and_capacity() {
        let m = encode(&text("ABC", true)).unwrap();
        // Micro QR : 11, 13, 15 ou 17 modules de côté, un seul motif de repérage.
        assert!([11, 13, 15, 17].contains(&m.len()) && has_finder(&m));
        assert!(matches!(encode(&text(&"x".repeat(200), true)), Err(EncoderError::MicroTooLong(_))));
    }

    #[test]
    fn svg_export_draws_the_modules() {
        let m = encode(&text("test", false)).unwrap();
        let svg = crate::export::svg::build_svg(&m, &crate::style::profile::StyleProfile::default());
        assert!(svg.contains("<svg") && svg.trim_end().ends_with("</svg>"));
        assert!(crate::export::svg::build_svg(&vec![], &crate::style::profile::StyleProfile::default()).is_empty());
    }
}
