use serde_json::{Map, Value};

use crate::IngestError;

const ROW_FIELDS: &[&str] = &[
    "id",
    "tanggal",
    "kode_provinsi",
    "nama_provinsi",
    "kode_kab_kota",
    "nama_kab_kota",
    "pasar_id",
    "level",
    "harga",
    "komoditas_id",
    "variant_id",
];
const MARKET_FIELDS: &[&str] = &[
    "id",
    "kode",
    "nama",
    "tipe_pasar_id",
    "kode_kab_kota",
    "lat",
    "lon",
];
const VARIANT_FIELDS: &[&str] = &["id", "kode", "nama"];
const COMMODITY_FIELDS: &[&str] = &["id", "nama"];

/// Keep only the fields Rantara uses (an allow-list, so new upstream fields never leak in).
/// The upstream rows carry the reporting officer's name, national id number, email and phone.
pub fn sanitize(raw: &str) -> Result<Value, IngestError> {
    let payload: Value = serde_json::from_str(raw)
        .map_err(|error| IngestError::new(format!("sp2kp: invalid JSON: {error}")))?;
    let rows = payload
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| IngestError::new("sp2kp: response has no 'data' array"))?;

    let mut out = Map::new();
    out.insert(
        "data".to_string(),
        Value::Array(rows.iter().map(sanitize_row).collect()),
    );
    for key in ["totalCount", "meta"] {
        if let Some(value) = payload.get(key) {
            out.insert(key.to_string(), value.clone());
        }
    }
    Ok(Value::Object(out))
}

fn sanitize_row(row: &Value) -> Value {
    let mut out = pick(row, ROW_FIELDS);
    for (key, fields) in [
        ("pasar", MARKET_FIELDS),
        ("variant", VARIANT_FIELDS),
        ("komoditas", COMMODITY_FIELDS),
    ] {
        let nested = match row.get(key) {
            Some(value @ Value::Object(_)) => Value::Object(pick(value, fields)),
            _ => Value::Null,
        };
        out.insert(key.to_string(), nested);
    }
    Value::Object(out)
}

fn pick(value: &Value, fields: &[&str]) -> Map<String, Value> {
    fields
        .iter()
        .filter_map(|field| {
            value
                .get(*field)
                .map(|found| (field.to_string(), found.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_personal_data_and_unknown_fields() {
        let raw = r#"{"data":[{"id":1,"harga":80000,"created_by":9,
            "creator":{"first_name":"A","email":"a@example.com","nik":"123","no_telp":"08"},
            "pasar":{"id":166,"nama":"Pasar Sehat Soreang","kontributor_id":3320},
            "variant":{"id":2,"nama":"Cabai Merah Keriting","harga_max":300000}}],
            "totalCount":1,"meta":{"page":1}}"#;
        let clean = sanitize(raw).unwrap().to_string();
        for leaked in [
            "creator",
            "created_by",
            "email",
            "nik",
            "no_telp",
            "kontributor_id",
        ] {
            assert!(!clean.contains(leaked), "{leaked} leaked: {clean}");
        }
        assert!(clean.contains("Pasar Sehat Soreang"));
        assert!(clean.contains("\"totalCount\":1"));
    }

    #[test]
    fn rejects_payload_without_rows() {
        assert!(sanitize(r#"{"message":"error"}"#).is_err());
    }
}
