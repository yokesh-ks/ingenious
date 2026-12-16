//! Document previews drawn on this computer (issue #630): PDF pages as
//! pictures and spreadsheets as tables, so the interface needs no PDF or
//! spreadsheet engine of its own. Office files become PDFs first, through
//! the same converter the old viewer used.

use std::io::Cursor;
use std::sync::Arc;

use api_types::{PdfDocument, PdfPageSize, SheetTable};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    Json,
};
use calamine::{Data, Reader};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use serde::Deserialize;
use services::office;

use crate::projects::{folder_root, viewed_path, ApiFailure, MAX_RAW_BYTES};
use crate::state::AppState;

/// The most rows a table sends; the rest are left out and `truncated` set.
pub const MAX_ROWS: usize = 5_000;
/// The most columns a table sends.
pub const MAX_COLUMNS: usize = 200;
/// The smallest and largest zoom a page is drawn at.
pub const MIN_SCALE: f32 = 0.25;
pub const MAX_SCALE: f32 = 4.0;
/// A drawn page's longest side, in pixels, whatever the zoom.
const MAX_SIDE: f32 = 4_096.0;

#[derive(Deserialize)]
pub struct PdfQuery {
    path: String,
    /// True for a Word, PowerPoint or other office file to convert first.
    #[serde(default)]
    office: bool,
}

#[derive(Deserialize)]
pub struct PageQuery {
    path: String,
    #[serde(default)]
    office: bool,
    /// Counted from 1.
    page: u32,
    scale: Option<f32>,
}

#[derive(Deserialize)]
pub struct TableQuery {
    path: String,
    sheet: Option<String>,
}

/// Whether a path is a spreadsheet or table the table route reads.
pub fn is_table(path: &str) -> bool {
    matches!(
        extension(path).as_str(),
        "csv" | "tsv" | "xlsx" | "xlsm" | "xlsb" | "xls" | "ods"
    )
}

fn extension(path: &str) -> String {
    path.rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

/// The PDF's bytes and any fonts the conversion lacked.
async fn pdf_bytes(
    root: &str,
    path: &str,
    office: bool,
) -> Result<(Arc<Vec<u8>>, Vec<String>), ApiFailure> {
    let (shown, full, meta) = viewed_path(root, path)?;
    if office {
        if meta.len() > office::MAX_INPUT_BYTES {
            return Err(ApiFailure::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                office::OfficeError::TooLarge.to_string(),
            ));
        }
        let converted = office::CONVERTER
            .convert(full, meta)
            .await
            .map_err(office_failure)?;
        return Ok((converted.pdf, converted.missing_fonts));
    }
    if extension(&shown) != "pdf" {
        return Err(ApiFailure::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            format!("{shown} is not a PDF"),
        ));
    }
    if meta.len() > MAX_RAW_BYTES {
        return Err(ApiFailure::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("{shown} is too large to show ({} bytes)", meta.len()),
        )
        .code("file_too_large")
        .param("path", shown));
    }
    let bytes = tokio::fs::read(&full).await.map_err(|err| {
        ApiFailure::new(
            StatusCode::BAD_REQUEST,
            format!("cannot read {shown}: {err}"),
        )
    })?;
    Ok((Arc::new(bytes), Vec::new()))
}

fn office_failure(error: office::OfficeError) -> ApiFailure {
    let status = match error {
        office::OfficeError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        office::OfficeError::Invalid => StatusCode::UNPROCESSABLE_ENTITY,
        office::OfficeError::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        office::OfficeError::Timeout => StatusCode::GATEWAY_TIMEOUT,
        office::OfficeError::Failed => StatusCode::BAD_GATEWAY,
    };
    ApiFailure::new(status, error.to_string())
}

fn unreadable() -> ApiFailure {
    ApiFailure::new(StatusCode::UNPROCESSABLE_ENTITY, "this PDF cannot be read")
        .code("pdf_unreadable")
}

/// Every page's size, in points.
pub fn page_sizes(bytes: Arc<Vec<u8>>) -> Result<Vec<PdfPageSize>, ApiFailure> {
    let pdf = Pdf::new(bytes).map_err(|_| unreadable())?;
    Ok(pdf
        .pages()
        .iter()
        .map(|page| {
            let (width, height) = page.render_dimensions();
            PdfPageSize {
                width: width.round().max(1.0) as u32,
                height: height.round().max(1.0) as u32,
            }
        })
        .collect())
}

/// The zoom actually used: within the allowed range, and small enough
/// that the page's longest side stays under the pixel limit.
pub fn clamp_scale(requested: Option<f32>, width: f32, height: f32) -> f32 {
    let wanted = requested
        .filter(|s| s.is_finite())
        .unwrap_or(1.0)
        .clamp(MIN_SCALE, MAX_SCALE);
    let side = width.max(height).max(1.0);
    wanted.min(MAX_SIDE / side)
}

/// One page drawn as a PNG. `page` counts from 1.
pub fn render_page(
    bytes: Arc<Vec<u8>>,
    page: u32,
    scale: Option<f32>,
) -> Result<Vec<u8>, ApiFailure> {
    let pdf = Pdf::new(bytes).map_err(|_| unreadable())?;
    let pages = pdf.pages();
    let index = (page as usize)
        .checked_sub(1)
        .filter(|i| *i < pages.len())
        .ok_or_else(|| {
            ApiFailure::new(StatusCode::NOT_FOUND, format!("there is no page {page}"))
        })?;
    let page = &pages[index];
    let (width, height) = page.render_dimensions();
    let scale = clamp_scale(scale, width, height);
    let pixmap = hayro::render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    pixmap
        .into_png()
        .map_err(|e| ApiFailure::internal(e.to_string()))
}

/// One sheet of a workbook or CSV file as text cells. `path` names the
/// format; `sheet` picks a sheet by name, the first when absent.
pub fn table_of(path: &str, bytes: Vec<u8>, sheet: Option<&str>) -> Result<SheetTable, ApiFailure> {
    let invalid = |why: String| {
        ApiFailure::new(StatusCode::UNPROCESSABLE_ENTITY, why).code("table_unreadable")
    };
    match extension(path).as_str() {
        ext @ ("csv" | "tsv") => {
            let mut reader = csv::ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .delimiter(if ext == "tsv" { b'\t' } else { b',' })
                .from_reader(bytes.as_slice());
            let mut rows = Vec::new();
            let mut truncated = false;
            for record in reader.records() {
                let record = record.map_err(|e| invalid(e.to_string()))?;
                if rows.len() == MAX_ROWS {
                    truncated = true;
                    break;
                }
                truncated |= record.len() > MAX_COLUMNS;
                rows.push(record.iter().take(MAX_COLUMNS).map(str::to_owned).collect());
            }
            let name = path.rsplit('/').next().unwrap_or(path).to_owned();
            Ok(SheetTable {
                sheets: vec![name.clone()],
                sheet: name,
                rows,
                truncated,
            })
        }
        _ => {
            let mut workbook = calamine::open_workbook_auto_from_rs(Cursor::new(bytes))
                .map_err(|e| invalid(e.to_string()))?;
            let sheets = workbook.sheet_names();
            let chosen = match sheet {
                Some(name) if sheets.iter().any(|s| s == name) => name.to_owned(),
                Some(name) => {
                    return Err(ApiFailure::new(
                        StatusCode::NOT_FOUND,
                        format!("there is no sheet named {name}"),
                    ))
                }
                None => sheets
                    .first()
                    .cloned()
                    .ok_or_else(|| invalid("the workbook has no sheets".into()))?,
            };
            let range = workbook
                .worksheet_range(&chosen)
                .map_err(|e| invalid(e.to_string()))?;
            let (height, width) = range.get_size();
            let truncated = height > MAX_ROWS || width > MAX_COLUMNS;
            let rows = range
                .rows()
                .take(MAX_ROWS)
                .map(|row| row.iter().take(MAX_COLUMNS).map(cell_text).collect())
                .collect();
            Ok(SheetTable {
                sheets,
                sheet: chosen,
                rows,
                truncated,
            })
        }
    }
}

fn cell_text(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::Error(e) => format!("#{e:?}").to_ascii_uppercase(),
        other => other.to_string(),
    }
}

/// `GET …/file/pdf?path=&office=`: the pages a PDF has, and their sizes.
pub async fn file_pdf<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<PdfQuery>,
) -> Result<Json<PdfDocument>, ApiFailure> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    let (bytes, missing_fonts) = pdf_bytes(&root, &query.path, query.office).await?;
    let pages = tokio::task::spawn_blocking(move || page_sizes(bytes))
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))??;
    Ok(Json(PdfDocument {
        pages,
        missing_fonts,
    }))
}

/// `GET …/file/pdf/page?path=&office=&page=&scale=`: one page as a PNG.
pub async fn file_pdf_page<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<PageQuery>,
) -> Result<axum::response::Response, ApiFailure> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    let (bytes, _) = pdf_bytes(&root, &query.path, query.office).await?;
    let (page, scale) = (query.page, query.scale);
    let png = tokio::task::spawn_blocking(move || render_page(bytes, page, scale))
        .await
        .map_err(|e| ApiFailure::internal(e.to_string()))??;
    let mut response = axum::response::Response::new(axum::body::Body::from(png));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// `GET …/file/table?path=&sheet=`: one sheet of a spreadsheet or CSV.
pub async fn file_table<const BY_SESSION: bool>(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<TableQuery>,
) -> Result<Json<SheetTable>, ApiFailure> {
    let root = folder_root::<BY_SESSION>(&state, &id).await?;
    let (shown, full, meta) = viewed_path(&root, &query.path)?;
    if !is_table(&shown) {
        return Err(ApiFailure::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            format!("{shown} is not a spreadsheet"),
        ));
    }
    if meta.len() > MAX_RAW_BYTES {
        return Err(ApiFailure::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("{shown} is too large to show ({} bytes)", meta.len()),
        )
        .code("file_too_large")
        .param("path", shown));
    }
    let sheet = query.sheet;
    let table = tokio::task::spawn_blocking(move || {
        let bytes = std::fs::read(&full).map_err(|err| {
            ApiFailure::new(
                StatusCode::BAD_REQUEST,
                format!("cannot read {shown}: {err}"),
            )
        })?;
        table_of(&shown, bytes, sheet.as_deref())
    })
    .await
    .map_err(|e| ApiFailure::internal(e.to_string()))??;
    Ok(Json(table))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A one-page PDF, 200 by 100 points, with a black square on it.
    pub(crate) fn tiny_pdf() -> Vec<u8> {
        let content = "0 0 0 rg 10 10 50 50 re f";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>".to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ];
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n{body}\nendobj\n", i + 1).bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for offset in offsets {
            out.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        out.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .bytes(),
        );
        out
    }

    #[test]
    fn a_pdf_lists_its_pages_and_draws_one() {
        let bytes = Arc::new(tiny_pdf());
        let pages = page_sizes(bytes.clone()).unwrap();
        assert_eq!(
            pages,
            vec![PdfPageSize {
                width: 200,
                height: 100
            }]
        );
        let png = render_page(bytes.clone(), 1, Some(2.0)).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        // Width and height sit in the IHDR chunk, after the 16-byte header.
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!((width, height), (400, 200));
        assert!(render_page(bytes.clone(), 0, None).is_err());
        assert!(render_page(bytes, 2, None).is_err());
        assert!(page_sizes(Arc::new(b"not a pdf".to_vec())).is_err());
    }

    #[test]
    fn zoom_stays_in_range_and_under_the_pixel_limit() {
        assert_eq!(clamp_scale(None, 600.0, 800.0), 1.0);
        assert_eq!(clamp_scale(Some(0.01), 600.0, 800.0), MIN_SCALE);
        assert_eq!(clamp_scale(Some(f32::NAN), 600.0, 800.0), 1.0);
        assert_eq!(clamp_scale(Some(4.0), 600.0, 800.0), 4.0);
        assert_eq!(clamp_scale(Some(4.0), 600.0, 2_048.0), 2.0);
    }

    #[test]
    fn a_csv_becomes_rows_of_cells() {
        let table = table_of(
            "data/people.csv",
            b"name,age\nAda,36\n\"Lee, Jo\",41,extra\n".to_vec(),
            None,
        )
        .unwrap();
        assert_eq!(table.sheets, vec!["people.csv"]);
        assert_eq!(table.rows[2], vec!["Lee, Jo", "41", "extra"]);
        assert!(!table.truncated);
        let tsv = table_of("t.tsv", b"a\tb\n".to_vec(), None).unwrap();
        assert_eq!(tsv.rows, vec![vec!["a", "b"]]);
    }

    #[test]
    fn long_tables_are_cut_and_say_so() {
        let mut csv = String::new();
        for i in 0..MAX_ROWS + 3 {
            csv.push_str(&format!("{i}\n"));
        }
        let table = table_of("big.csv", csv.into_bytes(), None).unwrap();
        assert_eq!(table.rows.len(), MAX_ROWS);
        assert!(table.truncated);
    }

    #[test]
    fn a_workbook_shows_any_of_its_sheets() {
        let bytes = include_bytes!("../fixtures/two-sheets.xlsx").to_vec();
        let first = table_of("money.xlsx", bytes.clone(), None).unwrap();
        assert_eq!(first.sheets, vec!["Budget", "Notes"]);
        assert_eq!(first.sheet, "Budget");
        assert_eq!(first.rows[0], vec!["Item", "Cost"]);
        assert_eq!(first.rows[1], vec!["Rent", "1200"]);
        assert_eq!(first.rows[2], vec!["Food", "310.5"]);
        let notes = table_of("money.xlsx", bytes.clone(), Some("Notes")).unwrap();
        assert_eq!(notes.rows, vec![vec!["Paid on the 1st"]]);
        assert!(table_of("money.xlsx", bytes, Some("Missing")).is_err());
        assert!(table_of("bad.xlsx", b"nope".to_vec(), None).is_err());
    }

    #[test]
    fn only_spreadsheets_count_as_tables() {
        assert!(is_table("a.CSV") && is_table("b.xlsx") && is_table("c.ods"));
        assert!(!is_table("d.docx") && !is_table("noext"));
    }
}
