# Price Data Sources

Survey of public Indonesian food-price sources, probed on 2026-12-22. "Endpoint" means the JSON
or file endpoint the public website itself calls; none of these are documented, versioned APIs,
so connectors must expect breaking changes and store the raw payload for reprocessing.

## Summary

| Source | Finest public grain | Chain level | Frequency (observed) | History | Access |
|---|---|---|---|---|---|
| **SP2KP** (Ministry of Trade) | **Individual market**, per variant | Retail (traditional / people's markets) | Daily, same day | From early 2024 | Public JSON, paginated |
| **Info Pangan Jakarta** | City (per market exists on the site) | Retail, Jakarta markets | Daily incl. weekends | Multi-year | Public XLSX export per city |
| **PIHPS** (Bank Indonesia) | Regency/city | Retail, modern retail, **wholesale**, producer | Retail daily (weekdays); **wholesale ~weekly**, carried forward | Multi-year | Public JSON grid |
| **Bapanas price panel** | Regency/city | Producer, wholesale, retail | Daily | Multi-year | **API key required**; monthly datasets on data.go.id |
| **Siskaperbapo** (East Java) | Individual market | Retail, producer, stock | Daily | – | HTML form with CSRF session; outside the first corridor |

No public source publishes **wholesale-market (pasar induk) prices or supply volumes** at daily
grain. SP2KP collects both internally (`Pasar Induk` market type, supply transactions) but the
export requires a login.

## SP2KP – most detailed public source

- Base: `https://api-sp2kp.kemendag.go.id`
- `GET /report/api/latest-price-dates?tipe_komoditas_id=1` – latest available date (was today).
- `GET /report/api/average-price-public?tanggal=YYYY-MM-DD&kode_kab_kota={BPS code}&variant_id={id}`
  – one row per market plus one regency average row (`pasar_id = null`). Also accepts
  `kode_provinsi`. Paginated (`meta.page`, `meta.last_page`). Without `tanggal` it returns the
  full history from 2024.
- `GET /master/api/komoditas` – commodities with variants. Chili (`komoditas_id` 11):
  `2` red curly chili, `9` large red chili, `10` red bird's-eye chili, `11` green bird's-eye chili.
- `GET /master/api/tipe-pasar` – market types; `8` people's market, `18` wholesale market
  (`Pasar Induk`), `6` traditional, `7` modern retail.
- Region codes are BPS codes (`3175` East Jakarta, `3376` Tegal City, `3273` Bandung City).
- Note: "Pasar Kramat Jati" in this data (`pasar_id` 27) is the **retail** market, not the
  Kramat Jati wholesale market.
- **Personal data:** rows embed the data-entry officer (`creator`: name, email, national ids).
  The connector must drop `creator`/`created_by` before storing anything.
- Login-only (not used): `/report/api/average-price/export-pasar-induk-excel` (wholesale
  markets, monthly), supply (`transaksi-pasokan`) and weekly stock data.

## Info Pangan Jakarta

- Base: `https://infopangan.jakarta.go.id/api2`
- `GET /v1/public/master-data/commodities?date=YYYY-MM-DD` – 45 commodities with province
  average, min, max, latest and previous price. Chili ids: `8` red curly, `9` large red,
  `10` red bird's-eye, `11` green bird's-eye, `12` shallot.
- `GET /v1/public/master-data/commodity/cities?commodityId={id}` – per-city latest/avg/min/max.
- `GET /v1/public/master-data/commodity/transaction/daily/export?commodityId=&cityId=&startDate=&endDate=`
  – XLSX, one row per day (date, price); also `weekly`, `monthly`, `yearly`.
- Per-market prices are shown on the site through an endpoint that requires a client header; not
  used. Ask the Jakarta food agency (Dinas KPKP) for official access if per-market grain is needed.

## PIHPS (Bank Indonesia)

- Base: `https://www.bi.go.id/hargapangan/WebSite/TabelHarga`
- `GetGridDataDaerah?price_type_id=&comcat_id=&province_id=&regency_id=&market_id=&tipe_laporan=1&start_date=&end_date=`
  – one row per commodity, one column per date (`dd/MM/yyyy`, values formatted `52,200`).
  Multiple regencies are averaged together, so query one regency at a time.
- `price_type_id`: `1` traditional market, `2` modern market, `3` wholesale traders, `4` producers.
- `comcat_id`: `com_13` large red chili, `com_14` red curly chili, `com_15` green bird's-eye,
  `com_16` red bird's-eye, `com_11` shallot.
- Reference lists: `GetRefPriceType`, `GetRefCommodityAndCategory`, `GetRefProvince`,
  `GetRefRegency?price_type_id=&ref_prov_id=`, `GetRefMarket?price_type_id=&ref_regency_id=`.
- Wholesale (`3`) covers e.g. Central Jakarta, Bandung, Semarang, Tegal. Values change about once a
  week and are carried forward on other weekdays; the `market_id` filter (individual wholesalers)
  had no effect on the public endpoint. No weekend values.
- Producer level (`4`) does not include Brebes.
- robots.txt allows `/`.

## Bapanas price panel

- Frontend `https://panelharga.badanpangan.go.id`, API `https://api-panelhargav2.badanpangan.go.id/api`.
- Price endpoints (`/front/harga-pangan-table-v2`, `/front/table-rekapitulasi`, …) return
  `Unauthorized. Invalid or missing API key.` Only `/provinces` and `/cities` are open.
- Official routes: a data request through Bapanas PPID / Satu Data Pangan, and the monthly
  producer and consumer averages published on data.go.id (CSV/JSON/XLSX).

## West Java coverage (checked 2026-12-22)

- **Origin side is thin.** PIHPS producer level lists Garut, Cianjur, Tasikmalaya, Sumedang,
  Subang, Cirebon and Karawang, but on the day checked Garut only had red bird's-eye chili at a
  flat value for two weeks and Cianjur had no chili values. SP2KP had no reporting market in Garut,
  Cianjur, Tasikmalaya Regency or West Bandung for red curly chili that day.
- **Destination side is usable.** SP2KP reports Bandung City (Astana Anyar, Sederhana),
  Bandung Regency, Majalengka and Tasikmalaya City markets daily; PIHPS has wholesale prices for
  Bandung, Bogor, Bekasi, Depok, Cirebon, Sukabumi and Tasikmalaya.
- **Wholesale markets:** Caringin is privately operated (PT Pengelola Pasar Induk Caringin, which
  signed a digitalization partnership with Telkom in 2023); Gedebage is city-owned. Neither
  publishes daily supply or price data.
- No provincial per-market price portal was found; a 2017 BI/TPID "Priangan" early-warning app
  covered 27 regencies/cities but its current status is unverified.

## Implications

1. Daily snapshots of **SP2KP** (per-market retail, same day) and **PIHPS** (retail, wholesale and
   producer, per regency) are implemented: `ingestor snapshot`, see `docs/operations.md`. SP2KP
   pages with `take`/`skip` (not `page`) and keeps history; its wholesale-market variants (94-99)
   return nothing publicly. History cannot be backfilled for sources that only show recent days.
2. Retail prices are a proxy for wholesale. The retail–wholesale margin has to be estimated
   (PIHPS wholesale vs retail for the same regency) until wholesale-market data is available.
3. Request official access for: SP2KP wholesale-market and supply data (Ministry of Trade),
   Bapanas price API, and Info Pangan Jakarta per-market data. These are the real differentiators
   and should be obtained under an agreement, not by working around access controls.
4. Before redistributing any of this through a paid API, confirm the terms of use with each
   publisher; government open data generally allows reuse with attribution, but none of these
   portals states it explicitly.
