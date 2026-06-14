use camino::Utf8PathBuf;

use crate::{
    database::{ids::FileId, tag::NamedTag},
    datacatpure::DataCaptureRuleError,
    error::TagManagerError,
};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileCategory {
    Unknown,
    Audio,
    Image,
    Text,
    /// Data which defines a page layout. E.g. PDFs.
    Document,
}

impl FileCategory {
    pub fn from_path(path: &Utf8PathBuf) -> FileCategory {
        let ext = path
            .extension()
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            // AVIF, BMP, DDS, EXR, FF, GIF, HDR, ICO, JPEG, PNG, PNM, QOI, TGA, TIFF, and WebP
            "png" | "jpg" | "jpeg" | "webp" | "avif" | "bmp" | "dds" | "exr" | "ff" | "gif"
            | "hdr" | "ico" | "pnm" | "qoi" | "tga" | "tiff" => FileCategory::Image,
            _ => FileCategory::Unknown,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileData {
    pub id: FileId,
    /// internal name (do we need such a thing?)
    pub name: String,
    // folder path the image belongs to --> this is not unique for a file, so don't do that
    // pub folder: Utf8PathBuf,
    /// the path to the image (inside the app)
    pub path: Utf8PathBuf,
    /// catgeory of image (extracted from path)
    pub category: FileCategory,
    /// available thumbnails
    pub thumbnails: Option<Utf8PathBuf>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtendedFileData {
    pub id: FileId,
    // tags of the file
    pub tags: Vec<NamedTag>,
}

#[derive(Debug, Copy, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TagExtractionDataStatus {
    // This should never happen
    UnknownError,
    // Valid extraction, tag exists for file
    Valid,
    // Valid extraction, tag had to be created
    // NewlyCreated,
    // Invalid extraction, tag already exists on file (overwrite?)
    Overwrite,
    // Invalid extraction, tag already exists with different payload type
    InvalidPayloadType,
    // Payload String could not be converted
    InvalidPayload,
    // Database Error
    DBError,
    // Invalid Extraction Rule (should not happen)
    InvalidExtractionRule,
}

impl From<TagManagerError> for TagExtractionDataStatus {
    fn from(value: TagManagerError) -> Self {
        match value {
            TagManagerError::TagAlreadyExists(_) => TagExtractionDataStatus::Overwrite,
            TagManagerError::PayloadInvalid => TagExtractionDataStatus::InvalidPayload,
            TagManagerError::IncongruentPayloadKind { given, expected } => {
                TagExtractionDataStatus::InvalidPayloadType
            }
            _ => TagExtractionDataStatus::UnknownError,
        }
    }
}

impl From<DataCaptureRuleError> for TagExtractionDataStatus {
    fn from(value: DataCaptureRuleError) -> Self {
        match value {
            DataCaptureRuleError::InvalidPayloadType => TagExtractionDataStatus::InvalidPayloadType,
            DataCaptureRuleError::InvalidPayload => TagExtractionDataStatus::InvalidPayload,
            _ => TagExtractionDataStatus::InvalidExtractionRule,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagExtractionData {
    pub rule: usize,
    pub tag: NamedTag,
    pub status: TagExtractionDataStatus,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportData {
    // if the image was already found
    pub duplicate: bool,
    // extracted tags
    pub extracted_tags: Vec<TagExtractionData>,
}

impl FileData {
    pub fn new(
        id: FileId,
        name: String,
        path: Utf8PathBuf,
        thumbnails: Option<Utf8PathBuf>,
    ) -> FileData {
        let category = FileCategory::from_path(&path);
        FileData {
            id,
            name,
            path,
            category,
            thumbnails,
        }
    }

    pub fn thumbnails(&mut self, v: Utf8PathBuf) {
        self.thumbnails = Some(v);
    }
}

impl ImportData {
    pub fn new(duplicate: bool) -> ImportData {
        ImportData {
            duplicate,
            extracted_tags: Vec::new(),
        }
    }

    pub fn extracted_tags(&mut self, tags: Vec<TagExtractionData>) {
        self.extracted_tags = tags;
    }
}
