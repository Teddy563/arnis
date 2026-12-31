# Regional styles

`kits.bin` holds the looks of houses by region, kind of quarter, age and use, written by
`tools/regional_kits.py` from the kits of the study (`FORMAT.md` there). `src/regional_style.rs` reads it.

    python3 tools/regional_kits.py KITS_DIR

`cities.bin` holds the places of 20,000 people and more, from Natural Earth's populated places
(public domain):

    python3 tools/regional_kits.py --cities ne_10m_populated_places_simple.geojson
