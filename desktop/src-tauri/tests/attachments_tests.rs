use std::fs;
use std::path::PathBuf;
use super::{read_image_data_url_for_project, AttachmentError, ATTACHMENTS_DIR, TEMP_DIR};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = crate::test_dirs::temp_dir().join(format!("vokia_att_test_{label}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn read_image_data_url_accepts_valid_attachment_image() {
    let root = temp_dir("valid");
    let att_dir = root.join(TEMP_DIR).join(ATTACHMENTS_DIR).join("1").join("abc123");
    fs::create_dir_all(&att_dir).unwrap();
    let img = att_dir.join("foto.png");
    fs::write(&img, b"\x89PNG\r\n").unwrap();

    let url = read_image_data_url_for_project(&root, None, &img).unwrap();
    assert_eq!(url, "data:image/png;base64,iVBORw0K");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn read_image_data_url_rejects_outside_attachments_dir() {
    let root = temp_dir("outside");
    fs::create_dir_all(root.join(TEMP_DIR).join(ATTACHMENTS_DIR)).unwrap();
    let outside = root.join("secret.png");
    fs::write(&outside, b"\x89PNG").unwrap();

    let err = read_image_data_url_for_project(&root, None, &outside).unwrap_err();
    assert!(matches!(err, AttachmentError::OutsideAttachmentsDir(_)));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn read_image_data_url_rejects_non_image_extension() {
    let root = temp_dir("ext");
    let att_dir = root.join(TEMP_DIR).join(ATTACHMENTS_DIR).join("1").join("abc123");
    fs::create_dir_all(&att_dir).unwrap();
    let pdf = att_dir.join("doc.pdf");
    fs::write(&pdf, b"%PDF-1.4").unwrap();

    let err = read_image_data_url_for_project(&root, None, &pdf).unwrap_err();
    assert!(matches!(err, AttachmentError::UnsupportedImage(_)));

    let _ = fs::remove_dir_all(&root);
}
