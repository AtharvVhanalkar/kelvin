use std::collections::BTreeMap;
use std::io::Read;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use serde::Serialize;
use serde_json::{Value, json};

use super::check::verify;
use super::fetch::{Fetcher, Freshness, Request};
use super::import::ImportReport;
use super::library::{FileWrite, PartLibrary};
use super::{LIBRARY_NICKNAME, PartError, file_safe_name};
use crate::import::altium::sch_records::sch_lib_id;
use crate::import::easyedapro::import_utils::{any_map_to_string_map, to_kicad_lib_id};
use crate::import::easyedapro::pcb_parser::{parse_footprint, reference_field};
use crate::import::easyedapro::sch_parser::{SchParser, field_of, replace_celsius};
use crate::pcb::footprint::LibId;
use crate::project::backup::sha256_hex;
use crate::pcb::text::FieldId as PcbFieldId;
use crate::sch::field::{Field, FieldId};
use crate::sch::lib_symbol::LibSymbol;

const BASE: &str = "https://pro.lceda.cn";
const DEVICE_SEARCH_URL: &str = "https://pro.lceda.cn/api/v5/devices/search";
const COMPONENT_SEARCH_URL: &str = "https://pro.lceda.cn/api/v5/components/search";
const SYSTEM_LIBRARY_UUID: &str = "0819f05c4eef4c71ace90d822a990e87";
const DATASTR_ROOT: &str = "https://modules.lceda.cn/datastr";
const SOURCE: &str = "JLCEDA/EasyEDA Pro official library, https://pro.lceda.cn";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeviceRow {
    pub uuid: String,
    pub title: String,
    pub number: String,
    pub mpn: String,
    pub manufacturer: String,
    pub package: String,
    pub description: String,
    pub datasheet: String,
    pub symbol_uuid: String,
    pub footprint_uuid: String,
    #[serde(skip)]
    pub raw: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeviceSearch {
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
    pub stale: bool,
    pub items: Vec<DeviceRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FootprintRow {
    pub uuid: String,
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FootprintSearch {
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
    pub stale: bool,
    pub items: Vec<FootprintRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockRow {
    pub uuid: String,
    pub name: String,
    pub description: String,
    pub library_uuid: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockSearch {
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
    pub stale: bool,
    pub items: Vec<BlockRow>,
}

pub struct Imported {
    pub report: ImportReport,
    pub writes: Vec<FileWrite>,
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

fn field_text(value: Option<&Value>) -> String {
    value.map(text_of).unwrap_or_default().trim().to_string()
}

fn parse_result(bytes: &[u8], what: &str) -> Result<Value, PartError> {
    let root: Value = serde_json::from_slice(bytes).map_err(|error| PartError::BadResponse { what: what.to_string(), message: error.to_string() })?;
    if root.get("success").and_then(Value::as_bool) != Some(true) {
        let message = root.get("message").or_else(|| root.get("msg")).and_then(Value::as_str).unwrap_or("the API refused the request");
        let code = root.get("code").and_then(Value::as_i64).unwrap_or(0);
        return Err(PartError::BadResponse { what: what.to_string(), message: format!("{message} (code {code})") });
    }
    Ok(root.get("result").cloned().unwrap_or(Value::Null))
}

fn list_rows(result: &Value) -> &[Value] {
    result.get("lists").and_then(|lists| lists.get("lcsc")).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn total_of(result: &Value) -> u64 {
    result.get("count").and_then(Value::as_u64).unwrap_or(0)
}

fn cache_key(kind: &str, query: &str, page: u64, page_size: u64, body: &str) -> String {
    let digest: String = sha256_hex(body.as_bytes()).chars().take(12).collect();
    let slug: String = file_safe_name(&format!("{kind}-{query}-{page}-{page_size}").to_lowercase(), &digest).chars().take(48).collect();
    format!("lceda/{kind}-{slug}-{digest}.json")
}

fn device_row(item: &Value) -> DeviceRow {
    let attributes = item.get("attributes").and_then(Value::as_object);
    let attr = |key: &str| attributes.and_then(|map| map.get(key)).map(text_of).unwrap_or_default().trim().to_string();
    let number = {
        let product = field_text(item.get("product_code"));
        if product.is_empty() { attr("Supplier Part") } else { product }
    };
    let title = {
        let display = field_text(item.get("display_title"));
        if display.is_empty() { field_text(item.get("title")) } else { display }
    };
    DeviceRow {
        uuid: field_text(item.get("uuid")),
        title,
        number,
        mpn: attr("Manufacturer Part"),
        manufacturer: attr("Manufacturer"),
        package: attr("Supplier Footprint"),
        description: attr("Description"),
        datasheet: attr("Datasheet"),
        symbol_uuid: field_text(item.pointer("/symbol/uuid")),
        footprint_uuid: field_text(item.pointer("/footprint/uuid")),
        raw: item.clone(),
    }
}

pub fn search_devices(fetcher: &Fetcher, query: &str, page: u64, page_size: u64) -> Result<DeviceSearch, PartError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(PartError::EmptyQuery);
    }
    let page = page.max(1);
    let page_size = page_size.clamp(1, 50);
    let body = json!({ "wd": query, "page": page, "pageSize": page_size }).to_string();
    let what = format!("the LCEDA device search for {query:?}");
    let key = cache_key("devices", query, page, page_size, &body);
    let (mut result, fetched) = fetcher.fetch(
        &key,
        &what,
        Freshness::Day,
        || Ok(Request::PostJson(DEVICE_SEARCH_URL, &body)),
        |bytes| {
            let parsed = parse_result(bytes, &what)?;
            let items = list_rows(&parsed).iter().map(device_row).collect();
            Ok(DeviceSearch { total: total_of(&parsed), page, page_size, stale: false, items })
        },
    )?;
    result.stale = fetched.stale_since.is_some();
    Ok(result)
}

fn footprint_row(item: &Value) -> FootprintRow {
    let title = {
        let display = field_text(item.get("display_title"));
        if display.is_empty() { field_text(item.get("title")) } else { display }
    };
    FootprintRow { uuid: field_text(item.get("uuid")), title, description: field_text(item.get("description")) }
}

pub fn search_footprints(fetcher: &Fetcher, query: &str, page: u64, page_size: u64) -> Result<FootprintSearch, PartError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(PartError::EmptyQuery);
    }
    let page = page.max(1);
    let page_size = page_size.clamp(1, 50);
    let body = json!({ "wd": query, "page": page, "pageSize": page_size, "docType": [4] }).to_string();
    let what = format!("the LCEDA footprint search for {query:?}");
    let key = cache_key("footprints", query, page, page_size, &body);
    let (mut result, fetched) = fetcher.fetch(
        &key,
        &what,
        Freshness::Day,
        || Ok(Request::PostJson(COMPONENT_SEARCH_URL, &body)),
        |bytes| {
            let parsed = parse_result(bytes, &what)?;
            let items = list_rows(&parsed).iter().map(footprint_row).collect();
            Ok(FootprintSearch { total: total_of(&parsed), page, page_size, stale: false, items })
        },
    )?;
    result.stale = fetched.stale_since.is_some();
    Ok(result)
}

fn parse_tags(value: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(value).unwrap_or_else(|_| {
        let text = value.trim();
        if text.is_empty() { Vec::new() } else { vec![text.to_string()] }
    })
}

fn block_row(item: &Value) -> BlockRow {
    let name = {
        let field = field_text(item.get("name"));
        if field.is_empty() { field_text(item.get("title")) } else { field }
    };
    let description = {
        let content = field_text(item.get("content"));
        if content.is_empty() { field_text(item.get("description")) } else { content }
    };
    BlockRow {
        uuid: field_text(item.get("uuid")),
        name,
        description,
        library_uuid: field_text(item.get("path")),
        tags: parse_tags(&field_text(item.get("custom_tags"))),
    }
}

pub fn search_blocks(fetcher: &Fetcher, query: &str, page: u64, page_size: u64) -> Result<BlockSearch, PartError> {
    let query = query.trim();
    let page = page.max(1);
    let page_size = page_size.clamp(1, 50);
    let body = json!({
        "uid": SYSTEM_LIBRARY_UUID,
        "wd": query,
        "page": page,
        "pageSize": page_size,
        "path": SYSTEM_LIBRARY_UUID,
        "needStr": false,
        "returnListStyle": "classifyarr",
        "docType": [17],
        "isProject": false,
    })
    .to_string();
    let what = format!("the LCEDA block search for {query:?}");
    let key = cache_key("blocks", query, page, page_size, &body);
    let (mut result, fetched) = fetcher.fetch(
        &key,
        &what,
        Freshness::Day,
        || Ok(Request::PostJson(COMPONENT_SEARCH_URL, &body)),
        |bytes| {
            let parsed = parse_result(bytes, &what)?;
            let items = list_rows(&parsed).iter().map(block_row).collect();
            Ok(BlockSearch { total: total_of(&parsed), page, page_size, stale: false, items })
        },
    )?;
    result.stale = fetched.stale_since.is_some();
    Ok(result)
}

struct DocSource {
    inline: Option<String>,
    url: String,
    key: String,
    iv: String,
}

fn doc_source(info: &Value, what: &str) -> Result<DocSource, PartError> {
    let get = |name: &str| info.get(name).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let inline = get("dataStr");
    if inline.starts_with('[') {
        return Ok(DocSource { inline: Some(inline), url: String::new(), key: String::new(), iv: String::new() });
    }
    let id = get("dataStrId");
    let key = get("key");
    let iv = get("iv");
    if id.is_empty() || key.is_empty() || iv.is_empty() {
        return Err(PartError::BadResponse { what: what.to_string(), message: "the document has neither plain text nor an encrypted source".to_string() });
    }
    let url = if id.starts_with("http://") || id.starts_with("https://") {
        id
    } else if id.len() > 8 {
        format!("{DATASTR_ROOT}/{}/{}/{}/{}/{}", &id[0..2], &id[2..4], &id[4..6], &id[6..8], &id[8..])
    } else {
        return Err(PartError::BadResponse { what: what.to_string(), message: format!("the document id {id:?} is too short") });
    };
    Ok(DocSource { inline: None, url, key, iv })
}

fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect()
}

fn decrypt_doc(bytes: &[u8], key_hex: &str, iv_hex: &str, what: &str) -> Result<String, PartError> {
    let bad = |message: String| PartError::BadResponse { what: what.to_string(), message };
    let key = hex_bytes(key_hex).ok_or_else(|| bad("the document key is not hexadecimal".to_string()))?;
    let iv = hex_bytes(iv_hex).ok_or_else(|| bad("the document IV is not hexadecimal".to_string()))?;
    if key.len() != 32 || iv.len() != 12 {
        return Err(bad(format!("unexpected key or IV length ({} and {})", key.len(), iv.len())));
    }
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| bad("the document key is not 32 bytes".to_string()))?;
    let plain = cipher.decrypt(Nonce::from_slice(&iv), bytes).map_err(|_| bad("the document did not decrypt".to_string()))?;
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(&plain[..]).read_to_end(&mut out).map_err(|error| bad(format!("the document did not decompress: {error}")))?;
    String::from_utf8(out).map_err(|error| bad(error.to_string()))
}

fn fetch_doc_text(fetcher: &Fetcher, info: Option<&Value>, what: &str) -> Result<String, PartError> {
    let info = info.filter(|value| value.is_object()).ok_or_else(|| PartError::NotFound(format!("{what} is missing from the LCEDA answer")))?;
    let source = doc_source(info, what)?;
    if let Some(text) = source.inline {
        return Ok(text);
    }
    let tail = source.url.rsplit('/').next().unwrap_or("doc").to_string();
    let key = format!("lceda/doc-{}", file_safe_name(&tail, "doc"));
    let (text, _) = fetcher.fetch(
        &key,
        what,
        Freshness::Forever,
        || Ok(Request::Get(source.url.clone())),
        |bytes| decrypt_doc(bytes, &source.key, &source.iv, what),
    )?;
    Ok(text)
}

fn json_lines(text: &str) -> Result<Vec<Value>, PartError> {
    text.replace("\r\n", "\n").replace('\r', "\n").split('\n').filter(|line| !line.trim().is_empty()).map(|line| {
        serde_json::from_str::<Value>(line).map_err(|error| PartError::BadResponse { what: "an LCEDA document".to_string(), message: error.to_string() })
    }).collect()
}

fn fetch_lines(fetcher: &Fetcher, info: Option<&Value>, what: &str) -> Result<Vec<Value>, PartError> {
    let text = fetch_doc_text(fetcher, info, what)?;
    json_lines(&text)
}

fn find_device(fetcher: &Fetcher, id: &str) -> Result<DeviceRow, PartError> {
    let id = id.trim();
    if id.is_empty() {
        return Err(PartError::EmptyQuery);
    }
    let search = search_devices(fetcher, id, 1, 10)?;
    let exact = |row: &DeviceRow| row.uuid.eq_ignore_ascii_case(id) || row.number.eq_ignore_ascii_case(id) || row.mpn.eq_ignore_ascii_case(id) || row.title.eq_ignore_ascii_case(id);
    let first = search.items.first().cloned();
    search.items.into_iter().find(exact).or(first).ok_or_else(|| PartError::NotFound(format!("LCEDA has no device for {id:?}")))
}

fn fetch_footprint_detail(fetcher: &Fetcher, uuid: &str, title: &str) -> Result<Value, PartError> {
    let url = format!("{BASE}/api/v5/components/{uuid}");
    let what = format!("the LCEDA footprint {title}");
    let key = format!("lceda/component-{}.json", file_safe_name(uuid, "component"));
    let (detail, _) = fetcher.fetch(&key, &what, Freshness::Day, || Ok(Request::Get(url.clone())), |bytes| parse_result(bytes, &what))?;
    if !detail.is_object() {
        return Err(PartError::NotFound(format!("LCEDA has no footprint document for {uuid:?}")));
    }
    Ok(detail)
}

fn looks_like_uuid(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn find_footprint(fetcher: &Fetcher, id: &str) -> Result<Value, PartError> {
    let id = id.trim();
    if id.is_empty() {
        return Err(PartError::EmptyQuery);
    }
    if looks_like_uuid(id) {
        return fetch_footprint_detail(fetcher, id, id);
    }
    let search = search_footprints(fetcher, id, 1, 10)?;
    let row = search.items.iter().find(|row| row.uuid.eq_ignore_ascii_case(id) || row.title.eq_ignore_ascii_case(id)).cloned().or_else(|| search.items.first().cloned()).ok_or_else(|| PartError::NotFound(format!("LCEDA has no footprint for {id:?}")))?;
    fetch_footprint_detail(fetcher, &row.uuid, &row.title)
}

fn add_hidden_field(symbol: &mut LibSymbol, name: &str, value: &str) {
    let value = value.trim();
    if value.is_empty() {
        return;
    }
    let ordinal = symbol.next_field_ordinal();
    let mut field = Field::new(FieldId::User, name, ordinal);
    field.set_text(value);
    field.text.visible = false;
    symbol.fields.push(field);
}

fn finish_symbol(symbol: &mut LibSymbol, name: &str, row: &DeviceRow, footprint_name: &str, attributes: &BTreeMap<String, String>) {
    symbol.name = name.to_string();
    symbol.lib_id = sch_lib_id(&to_kicad_lib_id(LIBRARY_NICKNAME, name));
    let value = if row.mpn.is_empty() { row.title.clone() } else { row.mpn.clone() };
    field_of(symbol, FieldId::Value).set_text(&value);
    field_of(symbol, FieldId::Footprint).set_text(&format!("{LIBRARY_NICKNAME}:{footprint_name}"));
    field_of(symbol, FieldId::Datasheet).set_text(&row.datasheet);
    field_of(symbol, FieldId::Description).set_text(&replace_celsius(&row.description));
    symbol.keywords = format!("{} {} {}", row.number, row.mpn, row.package).split_whitespace().collect::<Vec<_>>().join(" ");
    symbol.fp_filters = vec![footprint_name.to_string()];
    add_hidden_field(symbol, "LCSC", &row.number);
    add_hidden_field(symbol, "MPN", &row.mpn);
    add_hidden_field(symbol, "Manufacturer", &row.manufacturer);
    add_hidden_field(symbol, "Package", &row.package);
    add_hidden_field(symbol, "Source", SOURCE);
    for (key, value) in attributes {
        if matches!(key.as_str(), "Supplier Part" | "Manufacturer Part" | "Manufacturer" | "Supplier Footprint" | "Datasheet" | "Description" | "Symbol" | "Footprint" | "Designator" | "Add into BOM" | "Convert to PCB") {
            continue;
        }
        add_hidden_field(symbol, key, value);
    }
}

fn build_device_symbol(fetcher: &Fetcher, row: &DeviceRow) -> Result<(LibSymbol, BTreeMap<String, String>), PartError> {
    let attributes_value = row.raw.get("attributes").cloned().unwrap_or(Value::Null);
    let attributes = attributes_value.as_object().map(any_map_to_string_map).unwrap_or_default();
    let lines = fetch_lines(fetcher, row.raw.get("symbol_info"), &format!("the symbol of {}", row.number))?;
    let parsed = SchParser::default().parse_symbol(&lines, &attributes).map_err(|error| PartError::BadResponse { what: format!("the symbol of {}", row.number), message: error.0 })?;
    Ok((parsed.lib_symbol, attributes))
}

fn build_footprint_from_info(fetcher: &Fetcher, info: &Value, what: &str) -> Result<(crate::pcb::footprint::Footprint, String), PartError> {
    let lines = fetch_lines(fetcher, Some(info), what)?;
    let uuid = field_text(info.get("uuid"));
    let title = {
        let display = field_text(info.get("display_title"));
        if display.is_empty() { field_text(info.get("title")) } else { display }
    };
    let title = if title.is_empty() { uuid.clone() } else { title };
    let mut footprint = parse_footprint(&json!({}), &uuid, &lines).map_err(|error| PartError::BadResponse { what: what.to_string(), message: error.0 })?;
    let reference = reference_field(&mut footprint);
    if reference.text.base.text.contains('?') || reference.text.base.text.is_empty() {
        reference.text.base.text = "REF**".to_string();
    }
    Ok((footprint, title))
}

pub fn plan_device_import(library: &PartLibrary, fetcher: &Fetcher, id: &str, replace: bool) -> Result<Imported, PartError> {
    library.check_tables()?;
    let row = find_device(fetcher, id)?;
    let (mut symbol, attributes) = build_device_symbol(fetcher, &row)?;
    let footprint_info = row.raw.get("footprint_info").cloned().unwrap_or(Value::Null);
    let (mut footprint, fp_title) = build_footprint_from_info(fetcher, &footprint_info, &format!("the footprint of {}", row.number))?;
    let fp_wanted = file_safe_name(&fp_title, &row.number);
    footprint.fpid = LibId { library: String::new(), item: fp_wanted.clone() };
    footprint.lib_description = replace_celsius(&row.description);
    let (footprint_name, _) = library.free_footprint_name(&footprint, &row.number, &row.number, replace);
    if let Some(value) = footprint.fields.iter_mut().find(|field| field.id == PcbFieldId::Value) {
        value.text.base.text = footprint_name.clone();
    }
    let sym_source = if row.mpn.is_empty() { &row.title } else { &row.mpn };
    let sym_wanted = file_safe_name(sym_source, &row.number);
    finish_symbol(&mut symbol, &sym_wanted, &row, &footprint_name, &attributes);
    let (symbol_name, existing) = library.free_symbol_name(&symbol)?;
    symbol.name = symbol_name.clone();
    symbol.lib_id.item_name = symbol_name.clone();
    let already_present = existing.is_some();
    let mut writes = Vec::new();
    writes.push(library.footprint_write(&footprint, &footprint_name));
    let saved_symbol = match existing {
        Some(existing) if !replace => {
            if !existing.field(FieldId::Footprint).is_some_and(|field| field.text.text == format!("{LIBRARY_NICKNAME}:{footprint_name}")) {
                let mut linked = existing.clone();
                field_of(&mut linked, FieldId::Footprint).set_text(&format!("{LIBRARY_NICKNAME}:{footprint_name}"));
                writes.push(library.symbol_write(linked.clone())?);
                linked
            } else {
                existing
            }
        }
        _ => {
            writes.push(library.symbol_write(symbol.clone())?);
            symbol
        }
    };
    writes.extend(library.table_writes()?);
    let verification = verify(Some(&saved_symbol), Some(&footprint));
    let mut notes = Vec::new();
    if already_present && !replace {
        notes.push("the symbol is already in the library and is kept; set replace to draw it again".to_string());
    }
    notes.push("the 3D model is not downloaded".to_string());
    let report = ImportReport {
        number: row.number.clone(),
        mpn: row.mpn.clone(),
        manufacturer: row.manufacturer.clone(),
        package: row.package.clone(),
        description: replace_celsius(&row.description),
        datasheet: row.datasheet.clone(),
        supply: None,
        data_is_old: false,
        symbol_id: format!("{LIBRARY_NICKNAME}:{symbol_name}"),
        footprint_id: format!("{LIBRARY_NICKNAME}:{footprint_name}"),
        already_present,
        units: saved_symbol.unit_count,
        model: None,
        verification,
        notes,
        written: writes.iter().map(|write| write.path.clone()).collect(),
    };
    Ok(Imported { report, writes })
}

pub fn plan_footprint_import(library: &PartLibrary, fetcher: &Fetcher, id: &str, replace: bool) -> Result<Imported, PartError> {
    library.check_tables()?;
    let detail = find_footprint(fetcher, id)?;
    let title = {
        let display = field_text(detail.get("display_title"));
        if display.is_empty() { field_text(detail.get("title")) } else { display }
    };
    let (mut footprint, _) = build_footprint_from_info(fetcher, &detail, &format!("the LCEDA footprint {title}"))?;
    let wanted = file_safe_name(&title, "footprint");
    footprint.fpid = LibId { library: String::new(), item: wanted.clone() };
    footprint.lib_description = replace_celsius(&field_text(detail.get("description")));
    let (footprint_name, _) = library.free_footprint_name(&footprint, &title, &title, replace);
    if let Some(value) = footprint.fields.iter_mut().find(|field| field.id == PcbFieldId::Value) {
        value.text.base.text = footprint_name.clone();
    }
    let mut writes = vec![library.footprint_write(&footprint, &footprint_name)];
    writes.extend(library.table_writes()?);
    let verification = verify(None, Some(&footprint));
    let report = ImportReport {
        number: field_text(detail.get("uuid")),
        mpn: String::new(),
        manufacturer: String::new(),
        package: String::new(),
        description: replace_celsius(&field_text(detail.get("description"))),
        datasheet: String::new(),
        supply: None,
        data_is_old: false,
        symbol_id: String::new(),
        footprint_id: format!("{LIBRARY_NICKNAME}:{footprint_name}"),
        already_present: false,
        units: 0,
        model: None,
        verification,
        notes: vec!["the 3D model is not downloaded".to_string()],
        written: writes.iter().map(|write| write.path.clone()).collect(),
    };
    Ok(Imported { report, writes })
}
