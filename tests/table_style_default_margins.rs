//! An R2010+ TABLESTYLE whose cell styles keep AutoCAD's margins.
//!
//! AutoCAD's Standard table style leaves the margin override of its base
//! "Table" cell style off, and writes its margins (0.06) to DXF groups 40
//! and 41. Read from DWG, such a style had margins of 0, so a DXF written
//! from it and read back gave every cell style a margin of 0: AutoCAD then
//! drew the table's text against the cell edges.

use std::io::Cursor;

use acadrust::objects::{NamedTableCellStyle, ObjectType, TableCellStyleData, TableStyle};
use acadrust::types::DxfVersion;
use acadrust::{CadDocument, DwgReader, DwgWriter, DxfReader, DxfWriter};

fn standard(document: &CadDocument) -> &TableStyle {
    document
        .objects
        .values()
        .find_map(|object| match object {
            ObjectType::TableStyle(style) if style.name == "Standard" => Some(style),
            _ => None,
        })
        .expect("Standard table style")
}

fn standard_mut(document: &mut CadDocument) -> &mut TableStyle {
    document
        .objects
        .values_mut()
        .find_map(|object| match object {
            ObjectType::TableStyle(style) if style.name == "Standard" => Some(style),
            _ => None,
        })
        .expect("Standard table style")
}

fn dwg(document: &CadDocument) -> CadDocument {
    let bytes = DwgWriter::write_to_vec(document).expect("write DWG");
    DwgReader::from_stream(Cursor::new(bytes))
        .read()
        .expect("read DWG")
}

fn dxf(document: &CadDocument) -> CadDocument {
    let bytes = DxfWriter::new(document).write_to_vec().expect("write DXF");
    DxfReader::from_reader(Cursor::new(bytes))
        .expect("open DXF")
        .read()
        .expect("read DXF")
}

#[test]
fn table_style_without_margin_overrides_keeps_autocads_margins() {
    for version in [DxfVersion::AC1024, DxfVersion::AC1027, DxfVersion::AC1032] {
        let mut document = CadDocument::with_version(version);
        let style = standard_mut(&mut document);
        // AutoCAD's base cell style: no margins of its own.
        style.modern_style = Some(NamedTableCellStyle {
            cell_style: TableCellStyleData {
                data_flags: 1,
                margin_override_flags: 0,
                ..TableCellStyleData::default()
            },
            id: 4,
            style_type: 2,
            name: "Table".to_string(),
        });
        for (_, cell) in style.modern_overrides.iter_mut() {
            cell.cell_style.margin_override_flags = 0;
            cell.cell_style.horizontal_margin = 0.0;
            cell.cell_style.vertical_margin = 0.0;
        }

        let read = dwg(&document);
        let style = standard(&read);
        assert!(
            (style.horizontal_margin - 0.06).abs() < 1e-9,
            "{version:?}: horizontal margin {}",
            style.horizontal_margin
        );
        assert!(
            (style.vertical_margin - 0.06).abs() < 1e-9,
            "{version:?}: vertical margin {}",
            style.vertical_margin
        );

        // Through DXF, as an application that rewrites the style does.
        let mut through_dxf = dxf(&read);
        let style = standard_mut(&mut through_dxf);
        style.modern_style = None;
        style.modern_overrides.clear();
        style.raw_dxf_codes = None;
        style.ensure_cell_styles(|_| acadrust::Handle::NULL);
        for (_, cell) in &style.modern_overrides {
            let margins = cell.cell_style.margins().unwrap_or((0.06, 0.06));
            assert!(
                (margins.0 - 0.06).abs() < 1e-9 && (margins.1 - 0.06).abs() < 1e-9,
                "{version:?}: {} margins {margins:?}",
                cell.name
            );
        }
    }
}
